//! Local Wiki tool scope. The model may request only declared read tools, and
//! only source/image IDs issued during the current turn. Writes are explicit.
use super::{
    database, knowledge_images, semantic::SemanticEngine, vault, vault_navigation,
    NativeApplication, NativeResponse,
};
use crate::agents::{profiles, AgentController, ToolLoopHandler};
use rusqlite::{params, OptionalExtension};
use base64::{engine::general_purpose::STANDARD, Engine};
use crate::application::task_service::TaskApplicationService;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};
use uuid::Uuid;

const MAX_SOURCES: usize = 20;
const MAX_CHARS: usize = 4_000;
const MAX_IMAGES: usize = 3;
const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;

fn string<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
    value[field]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("invalid_input: {field} is required"))
}
fn id(value: &Value, field: &str) -> Result<String, String> {
    Uuid::parse_str(string(value, field)?)
        .map(|id| id.to_string())
        .map_err(|_| format!("invalid_input: {field}"))
}
fn chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}
fn byte_limited(mut s: String, max: usize) -> String {
    if s.len() > max {
        let mut end = max;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s.truncate(end);
    }
    s
}
pub(super) fn root_key(root: &Path) -> Result<String, String> {
    let path = root.canonicalize().map_err(|_| "Vault unavailable")?;
    Ok(format!(
        "{:x}",
        Sha256::digest(path.to_string_lossy().as_bytes())
    ))
}
fn code_free(markdown: &str) -> String {
    let mut fence = None;
    let mut out = String::new();
    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let c = trimmed.chars().next().unwrap();
            if fence == Some(c) {
                fence = None;
            } else if fence.is_none() {
                fence = Some(c);
            }
            continue;
        }
        if fence.is_none() {
            // Ignore literal link syntax in inline code as the Markdown reader does.
            let mut inline = false;
            for ch in line.chars() {
                if ch == '`' {
                    inline = !inline;
                    continue;
                }
                if !inline {
                    out.push(ch);
                }
            }
            out.push('\n');
        }
    }
    out
}
fn linked_notes(markdown: &str) -> Vec<String> {
    let text = code_free(markdown);
    let mut links = Vec::new();
    for part in text.split("[[").skip(1) {
        if let Some((target, _)) = part.split_once("]]") {
            links.push(
                target
                    .split('|')
                    .next()
                    .unwrap_or("")
                    .split('#')
                    .next()
                    .unwrap_or("")
                    .to_owned(),
            );
        }
    }
    for part in text.split("](").skip(1) {
        if let Some((target, _)) = part.split_once(')') {
            if target.split('#').next().unwrap_or("").ends_with(".md") {
                links.push(target.split('#').next().unwrap_or("").to_owned());
            }
        }
    }
    links
}
fn image_sources(markdown: &str) -> Vec<(String, String)> {
    let mut result = Vec::new();
    let text = code_free(markdown);
    for part in text.split("![").skip(1) {
        if let Some((alt, rest)) = part.split_once("](") {
            if let Some((target, _)) = rest.split_once(')') {
                if !target.is_empty()
                    && target.len() < 512
                    && (knowledge_images::valid_ref(target) || !target.contains(':'))
                {
                    result.push((chars(alt, 160), target.to_owned()));
                }
            }
        }
    }
    result
}
#[derive(Clone)]
struct Source {
    id: String,
    path: String,
    title: String,
    hash: String,
    excerpts: Vec<String>,
    dates: Value,
    activity: Option<Value>,
}
#[derive(Clone)]
struct Image {
    source_id: String,
    target: String,
    alt: String,
}
struct Evidence<'a> {
    db: &'a Path,
    root: &'a Path,
    semantic: &'a SemanticEngine,
    sources: Vec<Source>,
    images: BTreeMap<String, Image>,
    read_images: BTreeSet<String>,
    image_bytes: usize,
    queries: Vec<String>,
    searched: bool,
    evidence_bytes: usize,
    evidence_limit: usize,
    wiki_enabled: bool,
    task_enabled: bool,
    selected_tasks: BTreeSet<String>,
    proposed_log: Option<Value>,
    initial_visuals: Vec<String>,
}
impl<'a> Evidence<'a> {
    fn new(db: &'a Path, root: &'a Path, semantic: &'a SemanticEngine) -> Self {
        Self {
            db,
            root,
            semantic,
            sources: vec![],
            images: BTreeMap::new(),
            read_images: BTreeSet::new(),
            image_bytes: 0,
            queries: vec![],
            searched: false,
            evidence_bytes: 0,
            evidence_limit: 40_000,
            wiki_enabled: true,
            task_enabled: true,
            selected_tasks: BTreeSet::new(),
            proposed_log: None,
            initial_visuals: vec![],
        }
    }
    fn source(&self, id: &str) -> Result<&Source, String> {
        self.sources
            .iter()
            .find(|s| s.id == id)
            .ok_or("unknown source ID".into())
    }
    fn current(&self, source: &Source) -> Result<String, String> {
        if let Some(activity) = &source.activity {
            return Ok(activity["text"].as_str().unwrap_or("").to_owned());
        }
        let note = vault::read(self.root, &source.path, "en")?;
        if note["source_hash"] != source.hash {
            return Err("source changed; search again for a current revision".into());
        }
        Ok(note["markdown"].as_str().unwrap_or("").to_owned())
    }
    fn add_source(&mut self, result: &Value) -> Option<Value> {
        let path = result["path"].as_str()?;
        let hash = result["source_hash"].as_str()?;
        if let Some(source) = self
            .sources
            .iter()
            .find(|s| s.path == path && s.hash == hash)
        {
            return Some(
                json!({"sourceId":source.id,"title":source.title,"path":source.path,"dates":source.dates,"alreadyRetrieved":true}),
            );
        }
        if self.sources.len() >= 160 || (result["timeline"] != true && self.sources.iter().filter(|s| s.activity.is_none()).count() >= MAX_SOURCES) { return None; }
        let note = vault::read(self.root, path, "en").ok()?;
        if note["source_hash"] != hash {
            return None;
        }
        let markdown = note["markdown"].as_str()?;
        let source_id = format!("S{}", self.sources.len() + 1);
        let title = chars(result["title"].as_str().unwrap_or(path), 200);
        let snippet = result["snippet"].as_str().unwrap_or("");
        // Prefer an actual source window around an exact matched passage.
        let position = if snippet.is_empty() {
            None
        } else {
            markdown.find(snippet)
        };
        let offset = position
            .map(|p| markdown[..p].chars().count().saturating_sub(1000))
            .unwrap_or(0);
        let remaining = self.evidence_limit.saturating_sub(self.evidence_bytes);
        if remaining < 250 {
            return None;
        }
        let excerpt = byte_limited(
            markdown
                .chars()
                .skip(offset)
                .take(if result["timeline"]==true { 800 } else { MAX_CHARS })
                .collect::<String>(),
            remaining.min(if result["timeline"]==true {1200}else{4500}),
        );
        self.evidence_bytes += excerpt.len();
        let source = Source {
            id: source_id.clone(),
            path: path.into(),
            title,
            hash: hash.into(),
            excerpts: vec![excerpt.clone()],
            dates: document_dates(self.root, path, markdown),
            activity: None,
        };
        for (alt, target) in image_sources(markdown).into_iter().take(24) {
            if self.images.len() >= 100 {
                break;
            }
            let image_id = format!("I{}", self.images.len() + 1);
            self.images.insert(
                image_id,
                Image {
                    source_id: source_id.clone(),
                    target,
                    alt,
                },
            );
        }
        let description = self.describe(
            &source,
            &excerpt,
            offset,
            markdown.chars().count() > offset + excerpt.chars().count(),
        );
        self.sources.push(source);
        Some(description)
    }
    fn describe(&self, source: &Source, excerpt: &str, offset: usize, more: bool) -> Value {
        let images: Vec<Value> = self
            .images
            .iter()
            .filter(|(_, image)| image.source_id == source.id)
            .map(|(id, image)| json!({"imageId":id,"alt":image.alt}))
            .collect();
        json!({"sourceId":source.id,"title":source.title,"path":source.path,"revision":source.hash,"excerpt":excerpt,"offset":offset,"more":more,"images":images,"dates":source.dates,"kind":if source.activity.is_some(){"activity"}else{"document"},"activity":source.activity.as_ref().map(|a|json!({"kind":a["kind"],"eventAt":a["eventAt"],"taskId":a["taskId"]}))})
    }
    fn search(&mut self, args: Value) -> Result<Value, String> {
        self.searched = true;
        let mut ranked = Vec::new();
        let mut semantic_available = false;
        for query in args["queries"].as_array().ok_or("queries are required")? {
            let query = query.as_str().ok_or("invalid query")?.trim();
            if query.is_empty() || self.queries.len() >= 24 {
                continue;
            }
            if !self.queries.contains(&query.to_owned()) {
                self.queries.push(query.into());
            }
            let results = vault::search(self.db, self.semantic, query, 6, 0, true)?;
            semantic_available |= results["semantic_available"].as_bool().unwrap_or(false);
            ranked.push(results["results"].as_array().cloned().unwrap_or_default());
        }
        let mut included = BTreeSet::new();
        let mut documents = Vec::new();
        for index in 0..6 {
            for results in &ranked {
                if let Some(result) = results.get(index) {
                    let path = result["path"].as_str().unwrap_or("");
                    if !included.insert(path.to_owned()) {
                        continue;
                    }
                    if let Some(doc) = self.add_source(result) {
                        documents.push(doc);
                    }
                    if documents.len() >= 6 {
                        break;
                    }
                }
            }
            if documents.len() >= 6 {
                break;
            }
        }
        Ok(json!({"documents":documents,"semanticAvailable":semantic_available}))
    }
    fn search_tasks(&mut self,args:Value)->Result<Value,String>{
        let conn=database::open(self.db)?;
        let mut groups=Vec::new();
        let sql=r#"WITH titles AS (SELECT t.id,t.state,t.last_user_activity_at,COALESCE(r.title,t.id) title,COALESCE(r.detail,'')||char(10)||COALESCE(r.outcome,'')||char(10)||COALESCE(r.scope,'') body FROM tasks t LEFT JOIN task_revisions r ON r.task_id=t.id AND r.revision=t.current_revision),
        candidates(kind,id,task_id,stamp,title,body) AS (
          SELECT 'task',id,id,last_user_activity_at,title,title||char(10)||'Current state: '||state||char(10)||body FROM titles
          UNION ALL SELECT 'work_log',w.id,w.task_id,w.created_at,t.title,w.body||char(10)||w.image_summary FROM task_work_log_entries w JOIN titles t ON t.id=w.task_id
          UNION ALL SELECT 'work_log_comment',c.id,w.task_id,c.created_at,t.title,c.body FROM task_work_log_comments c JOIN task_work_log_entries w ON w.id=c.entry_id JOIN titles t ON t.id=w.task_id
          UNION ALL SELECT 'task_decision',d.id,d.task_id,d.created_at,t.title,d.kind||char(10)||d.payload_json FROM task_decisions d JOIN titles t ON t.id=d.task_id
          UNION ALL SELECT 'task_completed',c.id,c.task_id,c.created_at,t.title,c.evidence||char(10)||c.report FROM task_completions c JOIN titles t ON t.id=c.task_id
        ) SELECT kind,id,task_id,stamp,title,substr(CASE WHEN trim(body)='' THEN title ELSE body END,CASE WHEN instr(lower(body),lower(?1))>600 THEN instr(lower(body),lower(?1))-450 ELSE 1 END,1000) FROM candidates WHERE instr(lower(title),lower(?1))>0 OR instr(lower(body),lower(?1))>0 ORDER BY CASE WHEN instr(lower(title),lower(?1))>0 AND kind='task' THEN 0 WHEN instr(lower(body),lower(?1))>0 THEN 1 ELSE 2 END,julianday(stamp) DESC,kind,id LIMIT 8"#;
        let mut stmt=conn.prepare(sql).map_err(|e|e.to_string())?;
        for q in args["queries"].as_array().ok_or("queries are required")? {
            let q=q.as_str().ok_or("invalid task query")?.trim();if q.is_empty(){continue;}
            self.queries.push(format!("task: {q}"));
            let rows=stmt.query_map([q],|r|Ok(json!({"kind":r.get::<_,String>(0)?,"id":r.get::<_,String>(1)?,"taskId":r.get::<_,String>(2)?,"eventAt":r.get::<_,String>(3)?,"title":r.get::<_,String>(4)?,"text":r.get::<_,String>(5)?}))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
            groups.push(rows);
        }
        let mut seen=BTreeSet::new();let mut records=Vec::new();
        for i in 0..8 {for group in &groups {if let Some(r)=group.get(i){let key=format!("{}:{}",r["kind"],r["id"]);if seen.insert(key){if let Some(source)=self.add_activity_source(r){records.push(source);}}}if records.len()>=8 {break;}}if records.len()>=8{break;}}
        self.searched=true;
        Ok(json!({"records":records,"_progress":{"events":records.len()}}))
    }
    fn activity(&mut self, args: Value) -> Result<Value, String> {
        let start = chrono::NaiveDate::parse_from_str(string(&args,"startDate")?, "%Y-%m-%d").map_err(|_|"invalid startDate")?;
        let end = chrono::NaiveDate::parse_from_str(string(&args,"endDate")?, "%Y-%m-%d").map_err(|_|"invalid endDate")?;
        let days = (end-start).num_days();
        if !(0..=366).contains(&days) { return Err("activity date range must be between 1 and 367 local days".into()); }
        let offset = args["offset"].as_u64().unwrap_or(0) as usize;
        let limit = args["limit"].as_u64().unwrap_or(24) as usize;
        let (mut records, work_total)=if self.task_enabled{activity_rows(self.db,start,end,offset+limit)?}else{(vec![],0)};
        let listing=if self.wiki_enabled{vault_navigation::browse(self.root)?}else{json!({"notes":[]})};
        let mut doc_total=0usize;
        for doc in listing["notes"].as_array().into_iter().flatten() {
            let Some(stamp)=doc["modifiedAt"].as_i64().and_then(|v|chrono::DateTime::from_timestamp(v,0)) else {continue};
            let local=stamp.with_timezone(&chrono::Local);
            if local.date_naive()<start || local.date_naive()>end {continue;}
            doc_total+=1;
            records.push(json!({"kind":"document_modified","eventAt":local.to_rfc3339(),"sortAt":stamp.timestamp(),"path":doc["path"],"title":doc["title"]}));
        }
        records.sort_by(|a,b| b["sortAt"].as_i64().cmp(&a["sortAt"].as_i64()).then_with(|| a["kind"].as_str().cmp(&b["kind"].as_str())).then_with(||a["id"].as_str().or(a["path"].as_str()).cmp(&b["id"].as_str().or(b["path"].as_str()))));
        let total=work_total+doc_total;
        let mut events=Vec::new();
        let mut unavailable=0usize;
        for record in records.into_iter().skip(offset).take(limit) {
            if self.evidence_limit.saturating_sub(self.evidence_bytes)<250 {break;}
            let source = if record["kind"]=="document_modified" {
                let path=record["path"].as_str().unwrap_or("");
                vault::read(self.root,path,"en").ok().and_then(|note|self.add_source(&json!({"path":path,"title":record["title"],"source_hash":note["source_hash"],"timeline":true})))
            } else {self.add_activity_source(&record)};
            let mut row=json!({"kind":record["kind"],"eventAt":record["eventAt"],"title":record["title"],"taskId":record["taskId"]});
            if let Some(source)=source {row["source"]=source;} else {unavailable+=1;}
            events.push(row);
        }
        let returned=events.len();
        let next=offset+returned;
        self.searched=true;
        self.queries.push(format!("activity: {start}–{end}"));
        Ok(json!({"events":events,"startDate":start.to_string(),"endDate":end.to_string(),"total":total,"workEvents":work_total,"documentsModified":doc_total,"offset":offset,"nextOffset":next,"hasMore":next<total,"budgetExhausted":returned<limit && next<total,"unavailable":unavailable,"_progress":{"events":returned,"total":total}}))
    }
    fn add_activity_source(&mut self, record: &Value) -> Option<Value> {
        let path=format!("activity:{}:{}",record["kind"].as_str()?,record["id"].as_str()?);
        if let Some(existing)=self.sources.iter().find(|s|s.path==path) {
            return Some(self.describe(existing,existing.excerpts.first()?,0,false));
        }
        let remaining=self.evidence_limit.saturating_sub(self.evidence_bytes);
        if remaining<250 || self.sources.len()>=160 {return None;}
        let text=byte_limited(record["text"].as_str()?.trim().to_owned(),remaining.min(1200));
        if text.trim().is_empty(){return None;}
        let mut activity=record.clone();activity["text"]=json!(text);
        let source=Source{id:format!("S{}",self.sources.len()+1),path,title:chars(record["title"].as_str()?,200),hash:format!("{:x}",Sha256::digest(text.as_bytes())),excerpts:vec![text.clone()],dates:json!({"eventAt":record["eventAt"]}),activity:Some(activity)};
        self.evidence_bytes+=text.len();
        let result=self.describe(&source,&text,0,false);self.sources.push(source);Some(result)
    }
    fn read_document(&mut self, args: Value) -> Result<Value, String> {
        let id = string(&args, "sourceId")?;
        let source = self.source(id)?.clone();
        let offset = args["offset"].as_u64().ok_or("offset required")? as usize;
        let current = self.current(&source)?;
        let remaining = self.evidence_limit.saturating_sub(self.evidence_bytes);
        if remaining < 250 {
            return Err(
                "evidence text budget reached; synthesize previously returned sources".into(),
            );
        }
        let excerpt = byte_limited(
            current
                .chars()
                .skip(offset)
                .take(MAX_CHARS)
                .collect::<String>(),
            remaining.min(6000),
        );
        self.evidence_bytes += excerpt.len();
        let more = current.chars().count() > offset + excerpt.chars().count();
        if let Some(stored) = self.sources.iter_mut().find(|s| s.id == id) {
            if stored.excerpts.len() >= 8 {
                return Err("source read limit reached".into());
            }
            stored.excerpts.push(excerpt.clone());
        }
        Ok(self.describe(&source, &excerpt, offset, more))
    }
    fn read_image(&mut self, args: Value) -> Result<(Value, Vec<String>), String> {
        let id = string(&args, "imageId")?;
        if self.read_images.contains(id) {
            return Err("image already returned; use its previous visual".into());
        }
        if self.read_images.len() >= MAX_IMAGES {
            return Err("image call limit reached".into());
        }
        let image = self.images.get(id).ok_or("unknown image ID")?.clone();
        let source = self.source(&image.source_id)?.clone();
        let _ = self.current(&source)?;
        let value = if knowledge_images::valid_ref(&image.target) {
            knowledge_images::read(self.db, &image.target)?
        } else {
            vault_navigation::image(self.root, &source.path, &image.target)?
        };
        let data = value["dataUrl"].as_str().ok_or("image data unavailable")?;
        if !data.starts_with("data:image/png;base64,")
            && !data.starts_with("data:image/jpeg;base64,")
            && !data.starts_with("data:image/webp;base64,")
            && !data.starts_with("data:image/gif;base64,")
        {
            return Err("unsupported image".into());
        }
        if self.image_bytes + data.len() > MAX_IMAGE_BYTES {
            return Err("visual context limit reached".into());
        }
        self.image_bytes += data.len();
        self.read_images.insert(id.into());
        Ok((
            json!({"imageId":id,"sourceId":source.id,"alt":image.alt,"visual":"attached to the next input"}),
            vec![data.into()],
        ))
    }
    fn dispatch(&mut self, name: &str, args: Value) -> Result<(Value, Vec<String>), String> {
        let scopes=self.enabled_tool_scopes();
        if !crate::agents::contracts::get("wiki_chat",1)?.tool_available(name,scopes.as_deref()) {return Err("tool disabled by selected search scope".into());}
        let result = match name {
            "search_tasks" => self.search_tasks(args).map(|v|(v,vec![])),
            "propose_work_log" => self.propose_work_log(args).map(|v|(v,vec![])),
            "search_wiki" => {
                let with_images = args["includeImages"].as_bool().unwrap_or(false);
                let mut result = self.search(args)?;
                let mut visuals = Vec::new();
                let mut attached = Vec::new();
                if with_images {
                    let ids = result["documents"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .flat_map(|d| d["images"].as_array().into_iter().flatten())
                        .filter_map(|i| i["imageId"].as_str().map(str::to_owned))
                        .take(6)
                        .collect::<Vec<_>>();
                    for id in ids {
                        if visuals.len() >= 2 {
                            break;
                        }
                        if let Ok((meta, images)) = self.read_image(json!({"imageId":id})) {
                            attached.push(meta);
                            visuals.extend(images);
                        }
                    }
                }
                result["attachedImages"] = json!(attached);
                result["_progress"] =
                    json!({"documents":result["documents"].as_array().map(Vec::len)});
                Ok((result, visuals))
            }
            "list_activity" => self.activity(args).map(|v| (v, vec![])),
            "read_document" => self.read_document(args).map(|v| (v, vec![])),
            "read_image" => self.read_image(args),
            _ => return Err("unknown Wiki tool".into()),
        };
        Ok(result.unwrap_or_else(|error| (json!({"error":error}), vec![])))
    }
    fn propose_work_log(&mut self, args: Value) -> Result<Value,String> {
        let task_id=string(&args,"taskId")?;
        if !self.selected_tasks.contains(task_id) && !self.sources.iter().any(|s|s.activity.as_ref().is_some_and(|a|a["taskId"]==task_id)) {
            return Err("Select a Task or retrieve the exact Task before proposing a work log".into());
        }
        let body=string(&args,"body")?.trim();
        if body.chars().count()>12000 {return Err("Work log too long".into());}
        let task=TaskApplicationService::new(self.db).execute("task.get",&json!({"taskId":task_id}))?;
        if task["state"]=="completed" {return Err("Completed Task is read-only".into());}
        self.proposed_log=Some(json!({"taskId":task_id,"taskTitle":task["title"],"taskRevision":task["taskRevision"],"body":body}));
        self.searched=true;
        Ok(json!({"proposed":true,"saved":false,"taskId":task_id,"taskTitle":task["title"],"body":body}))
    }
    fn finish(&self, value: Value) -> Result<Value, String> {
        if !self.searched && self.selected_tasks.is_empty() && self.initial_visuals.is_empty() {
            return Err("Wiki agent must search the Vault before completing".into());
        }
        let mut citations = Vec::new();
        let mut seen = BTreeSet::new();
        for citation in value["citations"].as_array().ok_or("citations required")? {
            let source = self.source(string(citation, "sourceId")?)?;
            let _ = self.current(source)?;
            let quote = citation["quote"].as_str().unwrap_or("").trim();
            let image_ids = citation["imageIds"].as_array().ok_or("imageIds required")?;
            if (!quote.is_empty()
                && !source
                    .excerpts
                    .iter()
                    .any(|excerpt| excerpt.contains(quote)))
                || (quote.is_empty() && image_ids.is_empty())
                || image_ids.iter().any(|image| {
                    image.as_str().is_none_or(|id| {
                        !self.read_images.contains(id)
                            || self
                                .images
                                .get(id)
                                .is_none_or(|entry| entry.source_id != source.id)
                    })
                })
            {
                return Err("invalid Wiki citation: not supported by delivered source data".into());
            }
            if seen.insert(source.id.clone()) {
                citations.push(json!({"id":source.id,"path":source.path,"title":source.title,"revision":source.hash,"quote":quote,"kind":if source.activity.is_some(){"activity"}else{"document"},"dates":source.dates,"activity":source.activity.as_ref().map(|v|json!({"kind":v["kind"],"eventAt":v["eventAt"],"taskId":v["taskId"],"text":v["text"]})),"images":image_ids.iter().filter_map(|id| self.images.get(id.as_str()?).map(|i|json!({"id":id,"target":i.target,"alt":i.alt}))).collect::<Vec<_>>()}));
            }
        }
        // Unknown inline citations cannot be rendered as trusted references.
        if let Some(answer) = value["answer"].as_str() {
            for part in answer.split("[S").skip(1) {
                if let Some((number, _)) = part.split_once(']') {
                    if !number.is_empty()
                        && number.bytes().all(|v| v.is_ascii_digit())
                        && !seen.contains(&format!("S{number}"))
                    {
                        return Err("answer cites an unvalidated source".into());
                    }
                }
            }
        }
        let draft = &value["draft"];
        let title = draft["title"].as_str().unwrap_or("").trim();
        let body = draft["body"].as_str().unwrap_or("").trim();
        if title.is_empty() != body.is_empty() {
            return Err("incomplete new knowledge proposal".into());
        }
        let mut links = Vec::new();
        let mut linked = BTreeSet::new();
        for id in draft["linkIds"]
            .as_array()
            .ok_or("draft linkIds required")?
        {
            let source = self.source(id.as_str().ok_or("invalid link id")?)?;
            if source.activity.is_some() { return Err("knowledge links require Vault documents".into()); }
            if linked.insert(source.path.clone()) {
                links.push(json!({"id":source.id,"path":source.path,"title":source.title,"revision":source.hash}));
            }
        }
        let paths: Vec<String> = citations
            .iter()
            .chain(links.iter())
            .filter(|v|v["kind"]!="activity")
            .filter_map(|v| v["path"].as_str().map(str::to_owned))
            .collect();
        let graph = if paths.is_empty(){json!({"nodes":[],"edges":[]})}else{graph(self.root, Some(self.db), &paths)?};
        Ok(
            json!({"answer":value["answer"],"citations":citations,"queries":self.queries,"draft":if title.is_empty(){Value::Null}else{json!({"title":title,"body":body,"links":links})},"graph":graph,"workLog":self.proposed_log}),
        )
    }
}
impl ToolLoopHandler for Evidence<'_> {
    fn initial_images(&self)->Vec<String>{self.initial_visuals.clone()}
    fn enabled_tool_scopes(&self)->Option<Vec<&'static str>>{let mut scopes=vec![];if self.wiki_enabled{scopes.push("wiki");}if self.task_enabled{scopes.push("tasks");}Some(scopes)}
    fn dispatch(&mut self,name:&str,args:Value)->Result<(Value,Vec<String>),String>{Evidence::dispatch(self,name,args)}
    fn validate_final(&mut self,value:Value)->Result<Value,String>{self.finish(value)}
}

fn document_dates(root: &Path, path: &str, markdown: &str) -> Value {
    let info=fs::metadata(root.join(path)).ok();
    let stamp=|value:std::io::Result<std::time::SystemTime>| value.ok().map(|v|chrono::DateTime::<chrono::Local>::from(v).to_rfc3339());
    let normalized=markdown.replace("\r\n","\n");
    let metadata=normalized.strip_prefix("---\n").and_then(|s|s.split_once("\n---")).and_then(|(h,_)|serde_yaml::from_str::<Value>(h).ok()).unwrap_or(Value::Null);
    let mut declared=serde_json::Map::new();
    for key in ["date","created","created_at","updated","updated_at","published","published_at","released_at"] {
        if let Some(value)=metadata[key].as_str().filter(|v|v.len()<=64 && (chrono::NaiveDate::parse_from_str(v,"%Y-%m-%d").is_ok() || chrono::DateTime::parse_from_rfc3339(v).is_ok())) {declared.insert(key.into(),json!(value));}
    }
    json!({"modifiedAt":info.as_ref().and_then(|m|stamp(m.modified())),"fileCreatedAt":info.as_ref().and_then(|m|stamp(m.created())),"declared":declared})
}

// One chronological query across persisted user-visible work records. Text is
// bounded and every row retains its original record identifier and event time.
// Avoid raw AI transcripts, credentials and attachment bytes.
fn activity_rows(db:&Path,start:chrono::NaiveDate,end:chrono::NaiveDate,take:usize)->Result<(Vec<Value>,usize),String>{
    let conn=database::open(db)?;
    let sql=r#"WITH titles AS (SELECT t.id,COALESCE(r.title,t.id) title FROM tasks t LEFT JOIN task_revisions r ON r.task_id=t.id AND r.revision=t.current_revision),
    events(kind,id,task_id,stamp,title,body) AS (
      SELECT 'task_created',t.id,t.id,t.created_at,COALESCE(r.title,l.title),COALESCE(r.title,l.title)||char(10)||COALESCE(r.detail,'') FROM tasks t JOIN titles l ON l.id=t.id LEFT JOIN task_revisions r ON r.task_id=t.id AND r.revision=1
      UNION ALL SELECT 'task_revised',r.task_id||':'||r.revision,r.task_id,r.created_at,r.title,r.title||char(10)||r.detail||char(10)||r.outcome FROM task_revisions r WHERE r.revision>1
      UNION ALL SELECT 'work_log',w.id,w.task_id,w.created_at,l.title,trim(w.body||char(10)||w.image_summary) FROM task_work_log_entries w JOIN titles l ON l.id=w.task_id
      UNION ALL SELECT 'work_log_comment',c.id,w.task_id,c.created_at,l.title,c.body FROM task_work_log_comments c JOIN task_work_log_entries w ON w.id=c.entry_id JOIN titles l ON l.id=w.task_id
      UNION ALL SELECT 'task_state',s.id,s.task_id,s.created_at,l.title,s.from_state||' → '||s.to_state||' '||s.action||char(10)||s.reason FROM task_state_transitions s JOIN titles l ON l.id=s.task_id
      UNION ALL SELECT 'task_decision',d.id,d.task_id,d.created_at,l.title,d.kind||char(10)||d.payload_json FROM task_decisions d JOIN titles l ON l.id=d.task_id
      UNION ALL SELECT 'task_completed',c.id,c.task_id,c.created_at,l.title,trim(c.evidence||char(10)||c.report) FROM task_completions c JOIN titles l ON l.id=c.task_id
      UNION ALL SELECT 'checklist_updated',i.id,i.task_id,i.updated_at,l.title,i.body||CASE WHEN i.checked=1 THEN ' (checked)' ELSE ' (unchecked)' END FROM task_checklist_items i JOIN titles l ON l.id=i.task_id
      UNION ALL SELECT 'work_session_completed',r.id,r.task_id,r.finished_at,l.title,r.final_report FROM task_work_session_runs r JOIN titles l ON l.id=r.task_id WHERE r.status='succeeded' AND r.finished_at IS NOT NULL AND trim(r.final_report)<>''
    ), all_events AS (
      SELECT * FROM events
      UNION ALL SELECT 'user_activity',a.id,CASE WHEN a.entity_type='task' THEN a.entity_id ELSE '' END,a.created_at,COALESCE(l.title,p.statement,substr(c.text,1,200),a.entity_type),a.operation||char(10)||COALESCE(l.title,p.statement,substr(c.text,1,500),a.entity_type)
      FROM user_activity_events a LEFT JOIN titles l ON a.entity_type='task' AND l.id=a.entity_id LEFT JOIN problems p ON a.entity_type='problem' AND p.id=a.entity_id LEFT JOIN captures c ON a.entity_type='capture' AND c.id=a.entity_id
      WHERE NOT EXISTS(SELECT 1 FROM events e WHERE e.task_id=a.entity_id AND e.stamp=a.created_at)
    ), filtered AS (SELECT *,CAST((julianday(stamp)-2440587.5)*86400 AS INTEGER) sort_at FROM all_events WHERE length(stamp)>=10 AND (CASE WHEN length(stamp)=10 THEN date(stamp) ELSE date(stamp,'localtime') END) BETWEEN ?1 AND ?2)
    SELECT kind,id,task_id,stamp,title,substr(CASE WHEN trim(body)='' THEN title ELSE body END,1,1200),sort_at,count(*) OVER() FROM filtered ORDER BY sort_at DESC,kind,id LIMIT ?3"#;
    let mut stmt=conn.prepare(sql).map_err(|e|e.to_string())?;
    let rows=stmt.query_map(params![start.to_string(),end.to_string(),take as i64],|r|Ok((json!({"kind":r.get::<_,String>(0)?,"id":r.get::<_,String>(1)?,"taskId":r.get::<_,String>(2)?,"eventAt":r.get::<_,String>(3)?,"title":r.get::<_,String>(4)?,"text":r.get::<_,String>(5)?,"sortAt":r.get::<_,i64>(6)?}),r.get::<_,usize>(7)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    let total=rows.first().map_or(0,|(_,total)|*total);
    Ok((rows.into_iter().map(|(record,_)|record).collect(),total))
}

fn normalize(path: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for part in path.components() {
        match part {
            Component::Normal(p) => parts.push(p.to_str()?.to_owned()),
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop()?;
            }
            _ => return None,
        }
    }
    Some(parts.join("/"))
}
fn decode_link(target: &str) -> Option<String> {
    let bytes = target.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let read = |b: u8| match b {
                b'0'..=b'9' => Some(b - b'0'),
                b'a'..=b'f' => Some(b - b'a' + 10),
                b'A'..=b'F' => Some(b - b'A' + 10),
                _ => None,
            };
            out.push(read(*bytes.get(i + 1)?)? * 16 + read(*bytes.get(i + 2)?)?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
fn resolve_link(from: &str, target: &str, notes: &BTreeMap<String, String>) -> Option<String> {
    let decoded = decode_link(target)?;
    let target = decoded.as_str();
    if target.is_empty() || target.contains([':', '\\', '\0', '?']) {
        return None;
    }
    let name = if target.ends_with(".md") {
        target.to_owned()
    } else {
        format!("{target}.md")
    };
    let local = normalize(&Path::new(from).parent()?.join(&name));
    let root = normalize(Path::new(&name));
    for candidate in [local, root].into_iter().flatten() {
        if notes.contains_key(&candidate) {
            return Some(candidate);
        }
    }
    if !name.contains('/') {
        let mut matching = notes
            .keys()
            .filter(|path| path.rsplit('/').next() == Some(&name[..]));
        if let Some(first) = matching.next() {
            if matching.next().is_none() {
                return Some(first.clone());
            }
        }
    }
    None
}
fn graph(root: &Path, db: Option<&Path>, referenced: &[String]) -> Result<Value, String> {
    let listing = vault_navigation::browse(root)?;
    let notes: BTreeMap<String, String> = listing["notes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            Some((
                v["path"].as_str()?.to_owned(),
                v["title"].as_str()?.to_owned(),
            ))
        })
        .collect();
    let mut nodes: BTreeSet<String> = referenced
        .iter()
        .filter(|path| notes.contains_key(*path))
        .cloned()
        .collect();
    let mut edges = BTreeSet::new();
    for path in referenced {
        if let Ok(doc) = vault::read(root, path, "en") {
            for target in linked_notes(doc["markdown"].as_str().unwrap_or("")) {
                if let Some(to) = resolve_link(path, &target, &notes) {
                    if to != *path && (nodes.contains(&to) || nodes.len() < 24) {
                        nodes.insert(path.clone());
                        nodes.insert(to.clone());
                        edges.insert((path.clone(), to));
                    }
                }
            }
        }
    }
    if let Some(db) = db {
        let c = database::open(db)?;
        let refs: BTreeSet<&str> = referenced.iter().map(String::as_str).collect();
        for target in referenced {
            if nodes.len() >= 24 {
                break;
            }
            let name = Path::new(target)
                .file_stem()
                .and_then(|x| x.to_str())
                .unwrap_or("");
            if name.is_empty() {
                continue;
            }
            let mut q=c.prepare("SELECT path FROM vault_documents WHERE path<>? AND instr(body,?)>0 ORDER BY path LIMIT 80").map_err(|e|e.to_string())?;
            let candidates = q
                .query_map(params![target, name], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            for row in candidates {
                let path = row.map_err(|e| e.to_string())?;
                if !notes.contains_key(&path) {
                    continue;
                }
                if let Ok(doc) = vault::read(root, &path, "en") {
                    for link in linked_notes(doc["markdown"].as_str().unwrap_or("")) {
                        if let Some(to) = resolve_link(&path, &link, &notes) {
                            if refs.contains(to.as_str())
                                && to != path
                                && (nodes.contains(&path) || nodes.len() < 24)
                            {
                                nodes.insert(path.clone());
                                nodes.insert(to.clone());
                                edges.insert((path.clone(), to));
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(
        json!({"nodes":nodes.iter().map(|p|json!({"path":p,"title":notes.get(p).map(String::as_str).unwrap_or(p)})).collect::<Vec<_>>(),"edges":edges.iter().map(|(from,to)|json!({"from":from,"to":to})).collect::<Vec<_>>() }),
    )
}
const MAX_SELECTED_TASKS: usize = 8;
fn selected_task_ids(value: &Value) -> Result<Vec<String>,String> {
    let items=value.as_array().ok_or("invalid_input: taskIds must be an array")?;
    if items.len()>MAX_SELECTED_TASKS {return Err("Select up to eight Tasks".into());}
    let mut seen=BTreeSet::new();let mut ids=Vec::new();
    for item in items {
        let id=item.as_str().filter(|id|!id.trim().is_empty()&&id.chars().count()<=200).ok_or("invalid_input: taskId")?;
        if seen.insert(id.to_owned()){ids.push(id.to_owned());}
    }
    Ok(ids)
}
fn task_choices(conn:&rusqlite::Connection, ids:&[String])->Result<Vec<Value>,String>{
    let mut result=Vec::new();
    for id in ids {
        if let Some(title)=conn.query_row("SELECT r.title FROM tasks t JOIN task_revisions r ON r.task_id=t.id AND r.revision=t.current_revision WHERE t.id=?",[id],|r|r.get::<_,String>(0)).optional().map_err(|e|e.to_string())?{
            result.push(json!({"id":id,"title":title}));
        }
    }
    Ok(result)
}
fn task_catalog(app:&NativeApplication,input:&Value)->Result<Value,String>{
    let conn=database::open(&app.db_path)?;
    let query=chars(input["query"].as_str().unwrap_or(""),200);
    let mut q=conn.prepare("SELECT t.id,r.title,t.state FROM tasks t JOIN task_revisions r ON r.task_id=t.id AND r.revision=t.current_revision WHERE instr(lower(r.title),lower(?))>0 ORDER BY t.last_user_activity_at DESC,t.id LIMIT 60").map_err(|e|e.to_string())?;
    let rows=q.query_map([query],|r|Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"state":r.get::<_,String>(2)?}))).map_err(|e|e.to_string())?;
    Ok(json!({"tasks":rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?}))
}
fn save_selection(app:&NativeApplication,key:&str,input:&Value)->Result<Value,String>{
    let session=id(input,"sessionId")?;
    let ids=selected_task_ids(&input["taskIds"])?;
    let conn=database::open(&app.db_path)?;
    let tasks=task_choices(&conn,&ids)?;
    if tasks.len()!=ids.len(){return Err("A selected Task no longer exists".into());}
    conn.execute("INSERT INTO wiki_chat_task_selections(vault_key,session_id,task_ids_json) VALUES(?,?,?) ON CONFLICT(vault_key,session_id) DO UPDATE SET task_ids_json=excluded.task_ids_json",params![key,session,json!(ids).to_string()]).map_err(|e|e.to_string())?;
    Ok(json!({"selectedTasks":tasks}))
}
fn session_rows(
    app: &NativeApplication,
    key: &str,
    session: Option<&str>,
) -> Result<Value, String> {
    let conn = database::open(&app.db_path)?;
    if let Some(session) = session {
        let mut q=conn.prepare("SELECT turn_id,user_message,created_at,result_json,saved_path FROM wiki_chat_turns WHERE vault_key=? AND session_id=? ORDER BY created_at,rowid").map_err(|e|e.to_string())?;
        let rows = q
            .query_map(params![key, session], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut turns = Vec::new();
        for row in rows {
            let (id, user, created, raw, saved) = row.map_err(|e| e.to_string())?;
            let result: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
            turns.push(
                json!({"id":id,"user":user,"createdAt":created,"result":result,"savedPath":saved}),
            );
        }
        let saved:Option<String>=conn.query_row("SELECT task_ids_json FROM wiki_chat_task_selections WHERE vault_key=? AND session_id=?",params![key,session],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
        let ids=if let Some(raw)=saved {selected_task_ids(&serde_json::from_str(&raw).map_err(|e|e.to_string())?)?}
            else if let Some(last)=turns.last(){let screen=&last["result"]["screenContext"];
                if screen["taskIds"].is_array(){selected_task_ids(&screen["taskIds"])?}else{screen["taskId"].as_str().map(|id|vec![id.to_owned()]).unwrap_or_default()}}
            else{vec![]};
        Ok(json!({"turns":turns,"selectedTasks":task_choices(&conn,&ids)?}))
    } else {
        let mut q=conn.prepare("SELECT session_id,MIN(created_at),MAX(created_at),(SELECT x.user_message FROM wiki_chat_turns x WHERE x.vault_key=t.vault_key AND x.session_id=t.session_id ORDER BY x.created_at,x.rowid LIMIT 1) FROM wiki_chat_turns t WHERE vault_key=? GROUP BY session_id ORDER BY MAX(created_at) DESC LIMIT 100").map_err(|e|e.to_string())?;
        let rows=q.query_map([key],|r|Ok(json!({"id":r.get::<_,String>(0)?,"createdAt":r.get::<_,String>(1)?,"updatedAt":r.get::<_,String>(2)?,"title":chars(&r.get::<_,String>(3)?,80)}))).map_err(|e|e.to_string())?;
        Ok(json!({"sessions":rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?}))
    }
}
fn chat_attachments(value:&Value) -> Result<(Vec<Value>,Vec<Value>,Vec<String>),String> {
    let Some(items)=value.as_array() else {
        return if value.is_null(){Ok((vec![],vec![],vec![]))}else{Err("invalid_input: attachments".into())};
    };
    if items.len()>3 {return Err("Attach up to three files".into());}
    let mut stored=Vec::new();let mut metadata=Vec::new();let mut visuals=Vec::new();let mut image_bytes=0;let mut text_bytes=0;
    for item in items {
        let name=string(item,"name")?;
        if name.chars().count()>200 || name.contains(['/', '\\']) {return Err("invalid attachment name".into());}
        let media=string(item,"mediaType")?;
        let data=string(item,"data")?;
        if data.len()>3*1024*1024 {return Err("Attachment exceeds 2 MB".into());}
        let bytes=STANDARD.decode(data).map_err(|_|"Invalid attachment encoding")?;
        if bytes.len()>2*1024*1024 {return Err("Attachment exceeds 2 MB".into());}
        if matches!(media,"image/png"|"image/jpeg"|"image/webp"|"image/gif") {
            let valid=match media {"image/png"=>bytes.starts_with(b"\x89PNG\r\n\x1a\n"),"image/jpeg"=>bytes.starts_with(&[255,216,255]),"image/gif"=>bytes.starts_with(b"GIF87a")||bytes.starts_with(b"GIF89a"),"image/webp"=>bytes.starts_with(b"RIFF")&&bytes.get(8..12)==Some(b"WEBP"),_=>false};
            if !valid{return Err("Image type does not match its contents".into());}
            image_bytes+=bytes.len();if image_bytes>4*1024*1024{return Err("Total image attachments exceed 4 MB".into());}
            visuals.push(format!("data:{media};base64,{data}"));
            metadata.push(json!({"name":name,"mediaType":media,"visual":true}));
        }else{
            let text=std::str::from_utf8(&bytes).map_err(|_|"Only UTF-8 text files and PNG/JPEG/WebP/GIF images are supported")?;
            if text.contains('\0')||text.len()>20000{return Err("Text attachments must be UTF-8 and at most 20 KB each".into());}
            text_bytes+=text.len();if text_bytes>40000{return Err("Combined text attachments exceed 40 KB".into());}
            metadata.push(json!({"name":name,"mediaType":"text/plain","text":text,"visual":false}));
        }
        stored.push(json!({"name":name,"mediaType":if matches!(media,"image/png"|"image/jpeg"|"image/webp"|"image/gif"){media}else{"text/plain"},"data":data}));
    }
    Ok((stored,metadata,visuals))
}

fn screen_context(app:&NativeApplication,input:&Value,task_enabled:bool)->Result<(Value,BTreeSet<String>),String>{
    let screen=&input["screenContext"];
    if screen.is_null(){return Ok((Value::Null,BTreeSet::new()));}
    let view=string(screen,"view")?;
    if !matches!(view,"workbench"|"search"|"compass"|"reports"|"notepad"|"ai-setup"){return Err("invalid screen context".into());}
    let mut context=json!({"view":view});
    let legacy=!screen["taskIds"].is_array()&&screen.get("taskIds").is_none();
    let ids=if !task_enabled {vec![]}else if legacy {screen["taskId"].as_str().filter(|_|view=="workbench").map(|id|vec![id.to_owned()]).unwrap_or_default()}else{selected_task_ids(&screen["taskIds"])?};
    if ids.is_empty(){return Ok((context,BTreeSet::new()));}
    let conn=database::open(&app.db_path)?;
    let count=ids.len();
    let mut projections=Vec::new();
    for id in &ids {
        let row=conn.query_row("SELECT t.current_revision,t.state,r.title,r.detail,r.outcome,r.scope FROM tasks t JOIN task_revisions r ON r.task_id=t.id AND r.revision=t.current_revision WHERE t.id=?",[id],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,String>(5)?))).optional().map_err(|e|e.to_string())?.ok_or("A selected Task no longer exists; remove it from the conversation")?;
        let mut checklist=conn.prepare("SELECT checked,substr(body,1,800) FROM task_checklist_items WHERE task_id=? ORDER BY created_at,rowid LIMIT 40").map_err(|e|e.to_string())?;
        let checks=checklist.query_map([id],|r|Ok(format!("[{}] {}",if r.get::<_,i64>(0)?!=0{"x"}else{" "},r.get::<_,String>(1)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?.join("\n");
        let mut log=conn.prepare("SELECT created_at,substr(body,1,600),substr(image_summary,1,200) FROM task_work_log_entries WHERE task_id=? ORDER BY created_at DESC,rowid DESC LIMIT 12").map_err(|e|e.to_string())?;
        let logs=log.query_map([id],|r|Ok(format!("{} {} {}",r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?.join("\n");
        let limit=|n:usize| n/count;
        projections.push(json!({"id":id,"title":chars(&row.2,200),"revision":row.0,"state":row.1,"detail":chars(&row.3,limit(5000)),"outcome":chars(&row.4,limit(1500)),"scope":chars(&row.5,limit(1200)),"checklist":chars(&checks,limit(2000)),"recentWork":chars(&logs,limit(5000))}));
    }
    if legacy {context["task"]=projections.remove(0);}else{context["tasks"]=json!(projections);}
    Ok((context,ids.into_iter().collect()))
}

async fn turn(
    app: &NativeApplication,
    key: &str,
    input: &Value,
    progress: &mut (dyn FnMut(Value) + Send),
) -> Result<Value, String> {
    let session = id(input, "sessionId")?;
    let turn_id = id(input, "turnId")?;
    let message = string(input, "message")?.trim();
    if message.chars().count() > 20000 {
        return Err("invalid_input: message too long".into());
    }
    let mode = input["mode"].as_str().unwrap_or("ask");
    if !matches!(mode, "ask" | "add") {
        return Err("invalid_input: mode".into());
    }
    let locale = if input["locale"] == "ko" { "ko" } else { "en" };
    let (wiki_enabled,task_enabled)=if input.get("scope").is_none(){(true,true)}else{
        let scope=input["scope"].as_object().ok_or("invalid_input: scope")?;
        if scope.len()!=2{return Err("invalid_input: scope".into());}
        (scope.get("wiki").and_then(Value::as_bool).ok_or("invalid_input: wiki scope")?,scope.get("tasks").and_then(Value::as_bool).ok_or("invalid_input: task scope")?)
    };
    if !wiki_enabled && !task_enabled {return Err("Select at least one search scope".into());}
    let scope=json!({"wiki":wiki_enabled,"tasks":task_enabled});
    let (stored_attachments,mut attachment_context,mut visuals)=chat_attachments(&input["attachments"])?;
    let previous = session_rows(app, key, Some(&session))?;
    if let Some(existing) = previous["turns"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|t| t["id"] == turn_id)
    {
        let existing_scope=existing["result"].get("scope").cloned().unwrap_or_else(||json!({"wiki":true,"tasks":true}));
        if existing["user"] != message || existing_scope!=scope || existing["result"].get("attachments").cloned().unwrap_or(json!([]))!=json!(stored_attachments) || existing["result"].get("screenContext").cloned().unwrap_or(Value::Null)!=input["screenContext"] {
            return Err("turn ID already used with different input or search scope".into());
        }
        return Ok(existing.clone());
    }
    let (screen,task_ids)=screen_context(app,input,task_enabled)?;
    // Follow-up turns can refer to the latest attachments in this same conversation.
    if stored_attachments.is_empty() {
        if let Some(previous_turn)=previous["turns"].as_array().into_iter().flatten().rev().find(|t|t["result"]["attachments"].as_array().is_some_and(|a|!a.is_empty())){
            let (_,meta,images)=chat_attachments(&previous_turn["result"]["attachments"])?;
            attachment_context=meta;visuals=images;
        }
    }
    let mut history:Vec<Value>=previous["turns"].as_array().into_iter().flatten().rev().take(12).map(|t|json!({"user":byte_limited(t["user"].as_str().unwrap_or("").to_owned(),700),"answer":byte_limited(t["result"]["answer"].as_str().unwrap_or("").to_owned(),1300),"createdAt":t["createdAt"]})).collect();
    history.reverse();
    let context_budget = super::settings::context_size_bytes(&app.settings_path)?;
    while history.len() > 1 && json!(history).to_string().len() > context_budget / 4 {
        history.remove(0);
    }
    let routes = profiles::resolve(&app.settings_path)?;
    let candidate = routes.feature_agent("wiki_chat")?;
    let flow = crate::agents::workflow::Workflow::manifest(crate::agents::workflow_declaration(
        candidate,
    )?)?;
    let policy = flow
        .tool_loop
        .ok_or("Wiki workflow requires declared loop")?;
    let controller = AgentController::for_operation(&app.settings_path, "wiki_chat")?;
    let catalog: Vec<Value> =
        serde_yaml::from_str(include_str!("../../../wiki-tool-contracts.yaml"))
            .map_err(|e| e.to_string())?;
    let mut evidence = Evidence::new(&app.db_path, &app.vault, &app.semantic);
    evidence.evidence_limit = (context_budget / 2).clamp(4000, 120000);
    evidence.wiki_enabled=wiki_enabled;evidence.task_enabled=task_enabled;
    evidence.selected_tasks=task_ids;evidence.initial_visuals=visuals;
    if !attachment_context.is_empty() {evidence.searched=true;}
    let mut context=json!({"message":message,"mode":mode,"locale":locale,"history":history,"currentDate":chrono::Local::now().date_naive().to_string(),"currentTime":chrono::Local::now().to_rfc3339(),"scope":scope});
    if !screen.is_null(){context["screenContext"]=screen;}
    if !attachment_context.is_empty(){context["attachments"]=json!(attachment_context);}
    if context.get("attachments").is_some() || context.get("screenContext").and_then(|v|v.get("task").or_else(||v.get("tasks"))).is_some(){
        // Put the user's exact attachment contents ahead of older turns. Leave
        // room for tool results instead of silently truncating supplied files.
        while context.to_string().len()>context_budget.saturating_sub(4000) && context["history"].as_array().is_some_and(|h|!h.is_empty()){
            context["history"].as_array_mut().unwrap().remove(0);
        }
        let remaining=context_budget.saturating_sub(context.to_string().len());
        if remaining<4000{return Err("Wiki context exceeds the configured budget; attach smaller text files or increase Context Size".into());}
        evidence.evidence_limit=evidence.evidence_limit.min(remaining);
    }
    let mut result = controller
        .run_tool_loop(
            "wiki_chat",
            context,
            policy,
            &catalog,
            evidence,
            progress,
        )
        .await?;
    result["scope"]=scope;
    result["attachments"]=json!(stored_attachments);
    result["screenContext"]=input["screenContext"].clone();
    let created = chrono::Utc::now().to_rfc3339();
    let notification_id = persist_answer(
        app,
        key,
        AnswerRecord {
            session: &session,
            turn_id: &turn_id,
            message,
            mode,
            created: &created,
            result: &result,
        },
        locale,
    )?;
    Ok(json!({"id":turn_id,"user":message,"createdAt":created,"result":result,"savedPath":null,"notificationId":notification_id}))
}

struct AnswerRecord<'a> {
    session: &'a str,
    turn_id: &'a str,
    message: &'a str,
    mode: &'a str,
    created: &'a str,
    result: &'a Value,
}
fn persist_answer(
    app: &NativeApplication,
    key: &str,
    record: AnswerRecord<'_>,
    locale: &str,
) -> Result<String, String> {
    let AnswerRecord {
        session, turn_id, message, mode, created, result,
    } = record;
    let mut conn = database::open(&app.db_path)?;
    let tx = database::immediate_transaction(&mut conn)?;
    tx.execute(
        "INSERT INTO wiki_chat_turns(vault_key,session_id,turn_id,user_message,mode,created_at,result_json) VALUES(?,?,?,?,?,?,?)",
        params![key,session,turn_id,message,mode,created,result.to_string()],
    ).map_err(|e| e.to_string())?;
    let notification_id = Uuid::new_v4().to_string();
    let label = if locale == "ko" { "Wiki 답변 준비 완료" } else { "Wiki answer ready" };
    let title = format!("{label} · {}", chars(message, 60));
    let target = json!({"vaultKey":key,"sessionId":session,"turnId":turn_id});
    tx.execute(
        "INSERT INTO notifications(id,job_id,kind,title,target_json,created_at) VALUES(?,?,'wiki_chat_ready',?,?,CURRENT_TIMESTAMP)",
        params![notification_id,format!("wiki:{turn_id}"), title, target.to_string()],
    ).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(notification_id)
}
fn safe_dir(root: &Path, segments: &[&str]) -> Result<PathBuf, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let mut dir = root.clone();
    for segment in segments {
        dir.push(segment);
        match fs::create_dir(&dir) {
            Ok(()) => {},
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {},
            Err(error) => return Err(error.to_string()),
        }
        let meta = fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
        if !meta.is_dir()
            || meta.file_type().is_symlink()
            || !dir
                .canonicalize()
                .map_err(|e| e.to_string())?
                .starts_with(&root)
        {
            return Err("Wiki knowledge folder outside Vault".into());
        }
    }
    Ok(dir)
}
fn create_exclusive(dir: &Path, name: &str, content: &str) -> Result<(), String> {
    let target = dir.join(name);
    if target.exists() {
        if fs::symlink_metadata(&target)
            .map_err(|e| e.to_string())?
            .file_type()
            .is_symlink()
        {
            return Err("Wiki target is a symlink".into());
        }
        return if fs::read_to_string(&target).ok().as_deref() == Some(content) {
            Ok(())
        } else {
            Err("Wiki document already exists; original preserved".into())
        };
    }
    let temp = dir.join(format!(".wiki-{}.tmp", Uuid::new_v4()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        file.write_all(content.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        fs::hard_link(&temp, &target).map_err(|e| e.to_string())?;
        Ok(())
    })();
    let _ = fs::remove_file(temp);
    result
}
// Group supplementary notes by the first grounded source's existing topic.
fn addon_topic(draft: &Value) -> String {
    let Some(link) = draft["links"].as_array().and_then(|links| links.first()) else {
        return "General".into();
    };
    let path = Path::new(link["path"].as_str().unwrap_or(""));
    let parts: Vec<&str> = path.iter().filter_map(|part| part.to_str()).collect();
    let topic = match parts.as_slice() {
        ["Knowledge", "Add-ons", topic, .., _] => Some(*topic),
        ["Knowledge", "Wiki Chat", ..] => None,
        ["Knowledge", topic, .., _] => Some(*topic),
        [folder, .., _] if *folder != "Knowledge" => Some(*folder),
        _ => None,
    };
    let title = link["title"].as_str().or_else(|| path.file_stem().and_then(|name| name.to_str())).unwrap_or("General");
    super::document_filename::stem(topic.unwrap_or(title), "General")
}

// The turn ID remains in frontmatter for provenance and interrupted-save
// recovery, rather than leaking into the human-readable path.
fn addon_filename(dir: &Path, title: &str, turn_id: &str, content: &str) -> Result<String, String> {
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if !entry.file_type().is_ok_and(|kind| kind.is_file())
            || entry.path().extension().and_then(|v| v.to_str()) != Some("md") {
            continue;
        }
        // Only inspect the bounded frontmatter prefix of other notes.
        let mut prefix = Vec::new();
        fs::File::open(entry.path()).and_then(|f| f.take(8192).read_to_end(&mut prefix)).map_err(|e| e.to_string())?;
        let prefix = String::from_utf8_lossy(&prefix);
        let mut lines = prefix.lines();
        if lines.next() != Some("---") { continue; }
        let front = lines.take_while(|line| *line != "---").collect::<Vec<_>>().join("\n");
        let Ok(meta) = serde_yaml::from_str::<Value>(&front) else { continue; };
        if meta["wiki_chat_turn"] != turn_id { continue; }
        if super::vault_navigation::bounded_read(&entry.path(), content.len() as u64).is_ok_and(|bytes| bytes == content.as_bytes()) {
            return entry.file_name().into_string().map_err(|_| "invalid Wiki filename".into());
        }
        return Err("Wiki add-on already exists with different content; original preserved".into());
    }
    let stem = super::document_filename::stem(title, "Additional knowledge");
    super::document_filename::available(dir, &stem).map_err(|e| e.to_string())?
        .file_name().and_then(|name| name.to_str()).map(str::to_owned).ok_or("invalid Wiki filename".into())
}
fn save(app: &NativeApplication, key: &str, input: &Value) -> Result<Value, String> {
    let turn_id = id(input, "turnId")?;
    let mut conn = database::open(&app.db_path)?;
    let tx = database::immediate_transaction(&mut conn)?;
    let row=tx.query_row("SELECT user_message,created_at,result_json,saved_path FROM wiki_chat_turns WHERE vault_key=? AND turn_id=?",params![key,turn_id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,Option<String>>(3)?))).optional().map_err(|e|e.to_string())?.ok_or("Wiki turn not found")?;
    let (user, created, raw, saved) = row;
    let mut result: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    if let Some(path) = saved {
        tx.commit().map_err(|e| e.to_string())?;
        drop(conn);
        let indexed = vault::index(&app.db_path, &app.vault, &app.semantic, true, false).is_ok();
        return Ok(json!({"path":path,"result":result,"indexed":indexed}));
    }
    let draft = result["draft"].clone();
    if !draft.is_object() {
        return Err("no Wiki knowledge proposal".into());
    }
    let title = input["title"]
        .as_str()
        .unwrap_or(draft["title"].as_str().unwrap_or(""))
        .trim();
    let body = input["body"]
        .as_str()
        .unwrap_or(draft["body"].as_str().unwrap_or(""))
        .trim();
    if title.is_empty()
        || title.chars().count() > 200
        || body.is_empty()
        || body.chars().count() > 20000
        || title.contains('\n')
    {
        return Err("invalid_input: title or body".into());
    }
    let mut links = Vec::new();
    for link in draft["links"].as_array().into_iter().flatten() {
        let path = string(link, "path")?;
        let note = vault::read(&app.vault, path, "en")?;
        if note["source_hash"] != link["revision"] {
            return Err("linked document changed; create a fresh proposal".into());
        }
        if path.contains(['[', ']', '|', '\n', '#']) {
            return Err("unsupported link path".into());
        }
        links.push(format!(
            "- [{}] [[{}]]",
            link["id"].as_str().unwrap_or("source"),
            path
        ));
    }
    let quoted = user
        .lines()
        .map(|s| format!("> {s}"))
        .collect::<Vec<_>>()
        .join("\n");
    let render = |kind: &str| -> Result<String, String> {
        let meta=serde_yaml::to_string(&json!({"title":title,"type":kind,"created":created,"wiki_chat_turn":turn_id})).map_err(|e|e.to_string())?;
        Ok(format!("---\n{meta}---\n\n# {title}\n\n{body}\n\n## Original user input\n\n{quoted}\n\n## Related notes\n\n{}\n",links.join("\n")))
    };
    // Never rename previously saved documents or orphan an interrupted legacy
    // save: their existing paths may already be referenced from other notes.
    let legacy_name = format!("wiki-{turn_id}.md");
    let legacy_path = format!("Knowledge/Wiki Chat/{legacy_name}");
    let relative = if app.vault.join(&legacy_path).symlink_metadata().is_ok() {
        let dir = safe_dir(&app.vault, &["Knowledge", "Wiki Chat"])?;
        create_exclusive(&dir, &legacy_name, &render("wiki_chat_knowledge")?)?;
        legacy_path
    } else {
        let topic = addon_topic(&draft);
        let dir = safe_dir(&app.vault, &["Knowledge", "Add-ons", &topic])?;
        let content = render("knowledge_add_on")?;
        let filename = addon_filename(&dir, title, &turn_id, &content)?;
        create_exclusive(&dir, &filename, &content)?;
        format!("Knowledge/Add-ons/{topic}/{filename}")
    };
    let paths = result["graph"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["path"].as_str().map(str::to_owned))
        .chain(std::iter::once(relative.clone()))
        .collect::<Vec<_>>();
    result["graph"] = graph(&app.vault, Some(&app.db_path), &paths)?;
    result["draft"]["title"] = json!(title);
    result["draft"]["body"] = json!(body);
    tx.execute(
        "UPDATE wiki_chat_turns SET saved_path=?,result_json=? WHERE vault_key=? AND turn_id=?",
        params![relative, result.to_string(), key, turn_id],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    drop(conn);
    let indexed = vault::index(&app.db_path, &app.vault, &app.semantic, true, false).is_ok();
    Ok(json!({"path":relative,"result":result,"indexed":indexed}))
}
async fn save_work_log(app:&NativeApplication,key:&str,input:&Value)->Result<Value,String>{
    let turn=id(input,"turnId")?;
    let conn=database::open(&app.db_path)?;
    let raw:String=conn.query_row("SELECT result_json FROM wiki_chat_turns WHERE vault_key=? AND turn_id=?",params![key,&turn],|r|r.get(0)).map_err(|e|e.to_string())?;
    let mut result:Value=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    let proposal=result["workLog"].clone();
    let task=string(&proposal,"taskId")?;
    let body=string(&proposal,"body")?;
    if proposal["savedEntryId"].is_string(){return Ok(json!({"workLog":proposal}));}
    drop(conn);
    let response=Box::pin(app.execute_workflow(super::NativeOperation{name:"task.work-log.create".into(),input:json!({"taskId":task,"expectedTaskRevision":proposal["taskRevision"],"body":body,"operationId":format!("wiki-work-log:{turn}"),"locale":input["locale"].as_str().unwrap_or("en")})})).await;
    if response.status>=300{return Err(response.body["detail"].as_str().unwrap_or("Work log save failed").to_owned());}
    let entry_id=response.body["id"].as_str().ok_or("Work log receipt missing")?;
    result["workLog"]["savedEntryId"]=json!(entry_id);
    let conn=database::open(&app.db_path)?;
    // Preserve any concurrent Knowledge save; only update the work-log receipt.
    conn.execute("UPDATE wiki_chat_turns SET result_json=json_set(result_json,'$.workLog.savedEntryId',?) WHERE vault_key=? AND turn_id=?",params![entry_id,key,&turn]).map_err(|e|e.to_string())?;
    Ok(json!({"workLog":result["workLog"]}))
}

pub(super) async fn execute(app: &NativeApplication, name: &str, input: &Value) -> NativeResponse {
    execute_with_progress(app, name, input, &mut |_| {}).await
}
pub(super) async fn execute_with_progress(
    app: &NativeApplication,
    name: &str,
    input: &Value,
    progress: &mut (dyn FnMut(Value) + Send),
) -> NativeResponse {
    let result = async {
        let key = root_key(&app.vault)?;
        match name {
            "wiki.list" => {
                let session = input["sessionId"]
                    .as_str()
                    .map(|_| id(input, "sessionId"))
                    .transpose()?;
                session_rows(app, &key, session.as_deref())
            }
            "wiki.turn" => turn(app, &key, input, progress).await,
            "wiki.tasks" => task_catalog(app,input),
            "wiki.selection.save" => save_selection(app,&key,input),
            "wiki.save" => save(app, &key, input),
            "wiki.log.save" => save_work_log(app,&key,input).await,
            _ => Err("unknown Wiki action".into()),
        }
    }
    .await;
    match result {
        Ok(body) => NativeResponse { status: 200, body },
        Err(error) => NativeResponse {
            status: super::error_status(&error),
            body: json!({"detail":error}),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn answer_notification_is_atomic_and_bound_to_vault_and_turn() {
        for legacy_schema in [false, true] {
            assert_answer_notification(legacy_schema);
        }
    }
    fn assert_answer_notification(legacy_schema: bool) {
        let (_tmp, app, _) = fixture(None);
        if legacy_schema {
            super::super::jobs::install_legacy_notification_test_schema(&app.db_path);
        }
        let key = root_key(&app.vault).unwrap();
        let session = Uuid::new_v4().to_string();
        let turn_id = Uuid::new_v4().to_string();
        let result = json!({"answer":"Test answer","citations":[],"queries":[],"draft":null,"graph":{"nodes":[],"edges":[]}});
        let record = || AnswerRecord { session: &session, turn_id: &turn_id, message: "Question", mode: "ask", created: "2026-12-30T19:00:00Z", result: &result };
        let notice = persist_answer(&app, &key, record(), "ko").unwrap();
        let connection = database::open(&app.db_path).unwrap();
        let created: String = connection.query_row("SELECT created_at FROM notifications WHERE id=?", [&notice], |row| row.get(0)).unwrap();
        assert!(!created.is_empty());
        drop(connection);
        let rows = session_rows(&app, &key, Some(&session)).unwrap();
        assert_eq!(rows["turns"][0]["id"], turn_id);
        let notifications = super::super::jobs::notifications(&app.db_path, true, Some(&key)).unwrap();
        assert_eq!(notifications["unread_count"], 1);
        assert_eq!(notifications["notifications"][0]["id"], notice);
        assert_eq!(notifications["notifications"][0]["target"]["turnId"], turn_id);
        assert_eq!(notifications["notifications"][0]["target"]["sessionId"], session);
        assert_eq!(super::super::jobs::notifications(&app.db_path, true, Some("other-vault")).unwrap()["unread_count"], 0);
        assert!(persist_answer(&app, &key, record(), "ko").is_err());
        assert_eq!(super::super::jobs::notifications(&app.db_path, true, Some(&key)).unwrap()["unread_count"], 1);
        super::super::jobs::update_notification(&app.db_path, &notice, false).unwrap();
        assert_eq!(super::super::jobs::notifications(&app.db_path, true, Some(&key)).unwrap()["unread_count"], 0);
    }

    fn fixture(model: Option<&Path>) -> (tempfile::TempDir, NativeApplication, Value) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("vault");
        fs::create_dir(&root).unwrap();
        let corpus: Value =
            serde_json::from_str(include_str!("../../../tests/evals/wiki-chat-v1-v2.json"))
                .unwrap();
        for d in corpus["documents"].as_array().unwrap() {
            fs::write(
                root.join(d["path"].as_str().unwrap()),
                d["markdown"].as_str().unwrap(),
            )
            .unwrap();
        }
        fs::write(
            root.join("room.png"),
            include_bytes!("../../../tests/evals/feature-room-quote-v1.png"),
        )
        .unwrap();
        let db = tmp.path().join("db.sqlite");
        let app = if let Some(model) = model {
            NativeApplication::isolated_with_model(&root, &db, model).unwrap()
        } else {
            NativeApplication::isolated(&root, &db).unwrap()
        };
        use base64::{engine::general_purpose::STANDARD, Engine};
        let mut image = json!({"id":"fixture-room-image","data":STANDARD.encode(include_bytes!("../../../tests/evals/feature-room-quote-v1.png")),"mediaType":"image/png"});
        knowledge_images::annotate(&mut image, "fixture-room-image");
        let reference = image["assetRef"].as_str().unwrap().to_owned();
        let snapshot = json!({"sourceManifest":[{"content":{"image":image}}]});
        let conn = database::open(&app.db_path).unwrap();
        conn.execute("INSERT INTO tasks(id,created_at,last_user_activity_at) VALUES('wiki-fixture','now','now')",[]).unwrap();
        conn.execute("INSERT INTO knowledge_evidence_snapshots(id,task_id,task_revision,generation_snapshot_hash,journey_projection_revision,journey_source_set_hash,completion_snapshot_id,completion_snapshot_revision,manifest_json,freshness) VALUES('wiki-image-fixture','wiki-fixture',1,'wiki-image-fixture',1,'fixture','fixture','1',?,'current')",[snapshot.to_string()]).unwrap();
        drop(conn);
        let quote = root.join("quote.md");
        let markdown = fs::read_to_string(&quote)
            .unwrap()
            .replace("room.png", &reference);
        fs::write(quote, markdown).unwrap();
        fs::remove_file(root.join("room.png")).unwrap();
        vault::index(&app.db_path, &root, &app.semantic, true, false).unwrap();
        (tmp, app, corpus)
    }
    fn call(name: &str, args: Value, id: &str) -> Value {
        json!({"role":"assistant","content":null,"tool_calls":[{"id":id,"type":"function","function":{"name":name,"arguments":args.to_string()}}]})
    }
    async fn mock_server<F>(
        count: usize,
        mut response: F,
    ) -> (String, tokio::task::JoinHandle<Vec<Value>>)
    where
        F: FnMut(usize, &Value) -> Value + Send + 'static,
    {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let mut seen = Vec::new();
            for i in 0..count {
                let (mut sock, _) =
                    tokio::time::timeout(std::time::Duration::from_secs(15), listener.accept())
                        .await
                        .unwrap()
                        .unwrap();
                let mut bytes = Vec::new();
                let mut chunk = [0u8; 4096];
                let body = loop {
                    let n = sock.read(&mut chunk).await.unwrap();
                    assert!(n > 0);
                    bytes.extend_from_slice(&chunk[..n]);
                    if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                        let header = String::from_utf8_lossy(&bytes[..end]);
                        let len = header
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|n| n.trim().parse::<usize>().unwrap())
                            })
                            .unwrap();
                        if bytes.len() >= end + 4 + len {
                            break serde_json::from_slice::<Value>(&bytes[end + 4..end + 4 + len])
                                .unwrap();
                        }
                    }
                };
                let payload = json!({"choices":[{"message":response(i,&body)}]}).to_string();
                seen.push(body);
                sock.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",payload.len()).as_bytes()).await.unwrap();
            }
            seen
        });
        (base, task)
    }
    #[tokio::test]
    async fn declared_loop_real_native_search_image_proposal_and_save() {
        let (_tmp, app, _fixture) = fixture(None);
        let mut quote_id = String::new();
        let mut policy_id = String::new();
        let mut image_id = String::new();
        let (base,wire)=mock_server(3,move |i,body|{
            assert_eq!(body["tools"].as_array().unwrap().len(),6);
            if i==0 {return call("search_wiki",json!({"queries":["quote","policy"]}),"c1");}
            if i==1 {
                let tool=body["messages"].as_array().unwrap().last().unwrap();
                assert_eq!(tool["tool_call_id"],"c1");
                let result:Value=serde_json::from_str(tool["content"].as_str().unwrap()).unwrap();
                let docs=result["documents"].as_array().unwrap();
                let quote=docs.iter().find(|d|d["path"]=="quote.md").unwrap();
                let policy=docs.iter().find(|d|d["path"]=="policy.md").unwrap();
                quote_id=quote["sourceId"].as_str().unwrap().into();policy_id=policy["sourceId"].as_str().unwrap().into();
                image_id=quote["images"][0]["imageId"].as_str().unwrap().into();
                return call("read_image",json!({"imageId":image_id}),"c2");
            }
            let messages=body["messages"].as_array().unwrap();
            assert_eq!(messages[messages.len()-2]["tool_call_id"],"c2");
            assert!(messages.last().unwrap()["content"][1]["image_url"]["url"].as_str().unwrap().starts_with("data:image/png;base64,"));
            let result=json!({"answer":format!("Do not book before approval [{policy_id}]. Quote [{quote_id}]."),"citations":[{"sourceId":policy_id,"quote":"Written finance approval is required before booking or payment.","imageIds":[]},{"sourceId":quote_id,"quote":"","imageIds":[image_id]}],"draft":{"title":"Wait for approval","body":"I chose to wait for written approval.","linkIds":[policy_id,quote_id]}});
            json!({"role":"assistant","content":result.to_string()})
        }).await;
        super::super::settings::save_provider(
            &app.settings_path,
            &json!({"base_url":base,"model":"fixture","api_key":"fixture"}),
        )
        .unwrap();
        let session = Uuid::new_v4().to_string();
        let id = Uuid::new_v4().to_string();
        let before = fs::read(app.vault.join("policy.md")).unwrap();
        let result=execute(&app,"wiki.turn",&json!({"sessionId":session,"turnId":id,"message":"Add my decision to wait for finance using the quote image.","mode":"add"})).await;
        assert_eq!(result.status, 200, "{}", result.body);
        assert_eq!(wire.await.unwrap().len(), 3);
        assert_eq!(
            result.body["result"]["citations"].as_array().unwrap().len(),
            2
        );
        assert!(!app.vault.join("Knowledge/Add-ons").exists());
        let save_result = execute(&app, "wiki.save", &json!({"turnId":id})).await;
        assert_eq!(save_result.status, 200, "{}", save_result.body);
        assert_eq!(fs::read(app.vault.join("policy.md")).unwrap(), before);
        let path = save_result.body["path"].as_str().unwrap();
        assert!(path.starts_with("Knowledge/Add-ons/"));
        assert!(path.ends_with("/Wait for approval.md"));
        assert!(!path.contains(&id));
        assert!(!app.vault.join("Knowledge/Wiki Chat").exists());
        assert!(fs::read_to_string(app.vault.join(path))
            .unwrap()
            .contains("Original user input"));
        let search = vault::search(
            &app.db_path,
            &app.semantic,
            "Wait for approval",
            20,
            0,
            false,
        )
        .unwrap();
        assert!(search["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["path"] == path));
        let history = execute(&app, "wiki.list", &json!({"sessionId":session})).await;
        assert_eq!(history.body["turns"][0]["savedPath"], path);
    }
    #[test]
    fn search_can_return_bound_db_visuals_in_the_same_tool_result() {
        let (_tmp, app, _) = fixture(None);
        let mut evidence = Evidence::new(&app.db_path, &app.vault, &app.semantic);
        let (result, images) = evidence
            .dispatch(
                "search_wiki",
                json!({"queries":["quote","policy"],"includeImages":true}),
            )
            .unwrap();
        assert_eq!(images.len(), 1);
        assert!(images[0].starts_with("data:image/png;base64,"));
        assert_eq!(result["attachedImages"].as_array().unwrap().len(), 1);
        let id = result["attachedImages"][0]["imageId"].as_str().unwrap();
        assert!(evidence.read_images.contains(id));
        assert!(evidence.read_image(json!({"imageId":id})).is_err());
    }

    fn seed_recent_activity(app: &NativeApplication) -> String {
        let now=chrono::Local::now().date_naive();
        let today=now.to_string();
        let before=(now-chrono::Duration::days(15)).to_string();
        let conn=database::open(&app.db_path).unwrap();
        conn.execute("INSERT INTO tasks(id,current_revision,state,created_at,last_user_activity_at) VALUES('timeline-task',2,'in_progress',?1,?1),('old-task',1,'task',?2,?2)",params![today,before]).unwrap();
        conn.execute("INSERT INTO task_revisions(task_id,revision,title,detail,content_hash,created_at) VALUES('timeline-task',1,'Initial task','Initial detail','one',?1),('timeline-task',2,'Current task','Revised detail','two',?1),('old-task',1,'Outside range','Old detail','old',?2)",params![today,before]).unwrap();
        conn.execute("INSERT INTO task_work_log_entries(id,task_id,body,created_at) VALUES('timeline-log','timeline-task','Released the sync pipeline.',?1),('old-log','old-task','Old unrelated work.',?2)",params![today,before]).unwrap();
        conn.execute("INSERT INTO task_work_log_comments(id,entry_id,body,created_at) VALUES('timeline-comment','timeline-log','Verified downstream delivery.',?1)",[&today]).unwrap();
        conn.execute("INSERT INTO task_state_transitions(id,task_id,from_state,to_state,action,operation_id,created_at) VALUES('timeline-state','timeline-task','task','in_progress','start','timeline-op',?1)",[&today]).unwrap();
        fs::write(app.vault.join("unindexed-release.md"),format!("---\ncreated: {today}\n---\n# Recent release\nReleased the new pipeline.")).unwrap();
        today
    }

    #[tokio::test]
    async fn conversation_task_selections_are_vault_scoped_persistent_and_project_multiple_tasks() {
        let (_tmp,app,_)=fixture(None);
        seed_recent_activity(&app);
        let session=Uuid::new_v4().to_string();let other=Uuid::new_v4().to_string();
        let result=execute(&app,"wiki.selection.save",&json!({"sessionId":session,"taskIds":["timeline-task","old-task","timeline-task"]})).await;
        assert_eq!(result.status,200,"{}",result.body);
        assert_eq!(result.body["selectedTasks"].as_array().unwrap().len(),2);
        let history=execute(&app,"wiki.list",&json!({"sessionId":session})).await;
        assert_eq!(history.body["selectedTasks"][0]["title"],"Current task");
        assert_eq!(history.body["selectedTasks"][1]["title"],"Outside range");
        assert_eq!(execute(&app,"wiki.list",&json!({"sessionId":other})).await.body["selectedTasks"],json!([]));
        let catalog=execute(&app,"wiki.tasks",&json!({"query":"Outside"})).await;
        assert_eq!(catalog.body["tasks"][0]["id"],"old-task");
        let input=json!({"screenContext":{"view":"reports","taskIds":["timeline-task","old-task"]}});
        let (context,ids)=screen_context(&app,&input,true).unwrap();
        assert_eq!(context["tasks"].as_array().unwrap().len(),2);
        assert_eq!(context["tasks"][0]["revision"],2);
        assert!(context["tasks"][0]["recentWork"].as_str().unwrap().contains("Released the sync pipeline"));
        assert!(context["tasks"][1]["recentWork"].as_str().unwrap().contains("Old unrelated work"));
        let (no_context,no_ids)=screen_context(&app,&input,false).unwrap();assert!(no_context.get("tasks").is_none()&&no_ids.is_empty());
        let mut evidence=Evidence::new(&app.db_path,&app.vault,&app.semantic);evidence.selected_tasks=ids;
        assert!(evidence.propose_work_log(json!({"taskId":"old-task","body":"I reviewed this task."})).is_ok());
        assert!(evidence.propose_work_log(json!({"taskId":"missing","body":"Not authorized"})).is_err());
        assert_ne!(execute(&app,"wiki.selection.save",&json!({"sessionId":session,"taskIds":["missing"]})).await.status,200);
        assert_eq!(execute(&app,"wiki.selection.save",&json!({"sessionId":session,"taskIds":[]})).await.status,200);
        assert_eq!(execute(&app,"wiki.list",&json!({"sessionId":session})).await.body["selectedTasks"],json!([]));
    }

    #[tokio::test]
    async fn selected_tasks_reach_the_actual_agent_wire_from_other_views() {
        let (_tmp,app,_)=fixture(None);seed_recent_activity(&app);
        let (base,server)=mock_server(1,move |_,body|{
            let text=body["messages"][1]["content"].as_str().map(str::to_owned).unwrap_or_else(||body["messages"][1]["content"][0]["text"].as_str().unwrap().to_owned());
            let context:Value=serde_json::from_str(&text).unwrap();
            assert_eq!(context["screenContext"]["view"],"notepad");
            assert_eq!(context["screenContext"]["tasks"][0]["id"],"timeline-task");
            assert_eq!(context["screenContext"]["tasks"][1]["id"],"old-task");
            json!({"role":"assistant","content":json!({"answer":"Both selected tasks have recorded work.","citations":[],"draft":{"title":"","body":"","linkIds":[]}}).to_string()})
        }).await;
        super::super::settings::save_provider(&app.settings_path,&json!({"base_url":base,"model":"fixture","api_key":"fixture"})).unwrap();
        let response=execute(&app,"wiki.turn",&json!({"sessionId":Uuid::new_v4().to_string(),"turnId":Uuid::new_v4().to_string(),"message":"Compare my selected Tasks","mode":"ask","screenContext":{"view":"notepad","taskIds":["timeline-task","old-task"]}})).await;
        assert_eq!(response.status,200,"{}",response.body);assert_eq!(server.await.unwrap().len(),1);
    }

    #[test]
    fn timeline_includes_unindexed_notes_and_dated_work_without_semantic_search() {
        let (_tmp,app,_)=fixture(None);
        let today=seed_recent_activity(&app);
        let mut e=Evidence::new(&app.db_path,&app.vault,&app.semantic);
        let (page,_)=e.dispatch("list_activity",json!({"startDate":today,"endDate":today,"limit":2})).unwrap();
        assert!(page.get("error").is_none(),"{page}");
        assert!(page["hasMore"].as_bool().unwrap());
        assert_eq!(page["workEvents"],5);
        let (rest,_)=e.dispatch("list_activity",json!({"startDate":today,"endDate":today,"offset":page["nextOffset"],"limit":30})).unwrap();
        let rows=page["events"].as_array().unwrap().iter().chain(rest["events"].as_array().unwrap()).collect::<Vec<_>>();
        assert_eq!(rows.len(),page["total"].as_u64().unwrap() as usize);
        assert!(rows.iter().any(|r|r["kind"]=="work_log" && r["source"]["excerpt"]=="Released the sync pipeline."));
        assert!(rows.iter().any(|r|r["kind"]=="task_created" && r["title"]=="Initial task"));
        assert!(rows.iter().any(|r|r["source"]["path"]=="unindexed-release.md" && r["source"]["dates"]["declared"]["created"]==today));
        assert!(!rows.iter().any(|r|r["title"]=="Outside range"));
        assert!(e.activity(json!({"startDate":"invalid","endDate":today})).is_err());
    }

    #[test]
    fn task_and_wiki_scopes_filter_activity_and_search() {
        let (_tmp,app,_)=fixture(None);let today=seed_recent_activity(&app);
        let mut tasks=Evidence::new(&app.db_path,&app.vault,&app.semantic);tasks.wiki_enabled=false;
        assert!(tasks.dispatch("search_wiki",json!({"queries":["policy"]})).is_err());
        assert!(tasks.dispatch("read_image",json!({"imageId":"I1"})).is_err());
        let (result,_)=tasks.dispatch("search_tasks",json!({"queries":["sync pipeline","Current task"]})).unwrap();
        assert!(result["records"].as_array().unwrap().iter().any(|r|r["excerpt"].as_str().unwrap().contains("Released the sync pipeline")),"{result}");
        let (activity,_)=tasks.dispatch("list_activity",json!({"startDate":today,"endDate":today})).unwrap();assert_eq!(activity["documentsModified"],0);assert_eq!(activity["workEvents"],5);
        let mut wiki=Evidence::new(&app.db_path,&app.vault,&app.semantic);wiki.task_enabled=false;
        assert!(wiki.dispatch("search_tasks",json!({"queries":["sync"]})).is_err());
        let (activity,_)=wiki.dispatch("list_activity",json!({"startDate":today,"endDate":today})).unwrap();assert_eq!(activity["workEvents"],0);assert!(activity["documentsModified"].as_u64().unwrap()>0);
    }

    #[tokio::test]
    async fn contextual_chat_attachments_and_work_log_save_are_reviewed_and_idempotent() {
        let (_tmp,app,_)=fixture(None);
        seed_recent_activity(&app);
        let (base,server)=mock_server(2,move |i,body|{
            if i==0 {
                let parts=body["messages"][1]["content"].as_array().unwrap();
                let context:Value=serde_json::from_str(parts[0]["text"].as_str().unwrap()).unwrap();
                assert_eq!(context["screenContext"]["task"]["id"],"timeline-task");
                assert_eq!(context["screenContext"]["task"]["title"],"Current task");
                assert!(context["screenContext"]["task"]["recentWork"].as_str().unwrap().contains("Released the sync pipeline"));
                assert_eq!(context["attachments"][1]["text"],"Test report");
                assert!(parts[1]["image_url"]["url"].as_str().unwrap().starts_with("data:image/png;base64,"));
                return call("propose_work_log",json!({"taskId":"timeline-task","body":"I reviewed the test report."}),"log");
            }
            let tool:Value=serde_json::from_str(body["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap()).unwrap();
            assert_eq!(tool["saved"],false);
            json!({"role":"assistant","content":json!({"answer":"Review the proposed work log.","citations":[],"draft":{"title":"","body":"","linkIds":[]}}).to_string()})
        }).await;
        super::super::settings::save_provider(&app.settings_path,&json!({"base_url":base,"model":"fixture","api_key":"fixture"})).unwrap();
        let session=Uuid::new_v4().to_string();
        let turn_id=Uuid::new_v4().to_string();
        let payload=json!({"sessionId":session,"turnId":turn_id,"message":"Record my review","mode":"ask","screenContext":{"view":"workbench","taskId":"timeline-task"},"attachments":[{"name":"screen.png","mediaType":"image/png","data":STANDARD.encode(include_bytes!("../../../tests/evals/feature-room-quote-v1.png"))},{"name":"result.txt","mediaType":"text/plain","data":STANDARD.encode("Test report")}]});
        let response=execute(&app,"wiki.turn",&payload).await;
        assert_eq!(response.status,200,"{}",response.body);
        assert_eq!(response.body["result"]["workLog"]["body"],"I reviewed the test report.");
        assert_eq!(response.body["result"]["attachments"].as_array().unwrap().len(),2);
        let count=||database::open(&app.db_path).unwrap().query_row("SELECT count(*) FROM task_work_log_entries WHERE task_id='timeline-task'",[],|r|r.get::<_,i64>(0)).unwrap();
        assert_eq!(count(),1);
        let saved=execute(&app,"wiki.log.save",&json!({"turnId":turn_id})).await;
        assert_eq!(saved.status,200,"{}",saved.body);
        assert!(saved.body["workLog"]["savedEntryId"].is_string());
        let retry=execute(&app,"wiki.log.save",&json!({"turnId":turn_id})).await;
        assert_eq!(retry.body,saved.body);assert_eq!(count(),2);
        let list=execute(&app,"wiki.list",&json!({"sessionId":session})).await;
        assert_eq!(list.body["turns"][0]["result"]["workLog"]["savedEntryId"],saved.body["workLog"]["savedEntryId"]);
        assert_eq!(server.await.unwrap().len(),2);
    }

    #[test]
    fn attachment_validation_rejects_invalid_binary_and_unbound_work_log_target(){
        let (_tmp,app,_)=fixture(None);seed_recent_activity(&app);
        assert!(chat_attachments(&json!([{"name":"fake.png","mediaType":"image/png","data":STANDARD.encode("hello")}])).is_err());
        assert!(chat_attachments(&json!([{"name":"data.bin","mediaType":"application/octet-stream","data":STANDARD.encode([0,255,0])}])).is_err());
        let mut evidence=Evidence::new(&app.db_path,&app.vault,&app.semantic);
        assert!(evidence.propose_work_log(json!({"taskId":"timeline-task","body":"Unbound"})).is_err());
        evidence.selected_tasks.insert("timeline-task".into());
        assert!(evidence.propose_work_log(json!({"taskId":"old-task","body":"Wrong task"})).is_err());
    }

    #[tokio::test]
    async fn native_task_only_scope_removes_wiki_tools_from_model_request() {
        let (_tmp,app,_)=fixture(None);seed_recent_activity(&app);
        let (base,server)=mock_server(2,move |i,body|{
            let names=body["tools"].as_array().unwrap().iter().map(|v|v["function"]["name"].as_str().unwrap()).collect::<Vec<_>>();
            assert!(names.contains(&"search_tasks"));assert!(!names.contains(&"search_wiki"));assert!(!names.contains(&"read_image"));
            if i==0{return call("search_tasks",json!({"queries":["sync pipeline"]}),"task-search");}
            let result:Value=serde_json::from_str(body["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap()).unwrap();
            let record=result["records"].as_array().unwrap().iter().find(|r|r["excerpt"].as_str().unwrap_or("").contains("Released the sync pipeline.")).unwrap();
            let id=record["sourceId"].as_str().unwrap();
            json!({"role":"assistant","content":json!({"answer":format!("Released the sync pipeline. [{id}]"),"citations":[{"sourceId":id,"quote":"Released the sync pipeline.","imageIds":[]}],"draft":{"title":"","body":"","linkIds":[]}}).to_string()})
        }).await;
        super::super::settings::save_provider(&app.settings_path,&json!({"base_url":base,"model":"fixture","api_key":"fixture"})).unwrap();
        let result=execute(&app,"wiki.turn",&json!({"sessionId":Uuid::new_v4().to_string(),"turnId":Uuid::new_v4().to_string(),"message":"sync pipeline task","mode":"ask","scope":{"wiki":false,"tasks":true}})).await;
        assert_eq!(result.status,200,"{}",result.body);assert_eq!(result.body["result"]["scope"],json!({"wiki":false,"tasks":true}));assert_eq!(server.await.unwrap().len(),2);
    }

    #[tokio::test]
    async fn native_turn_provides_current_time_and_validates_activity_citation() {
        let (_tmp,app,_)=fixture(None);
        let today=seed_recent_activity(&app);
        let (base,server)=mock_server(2, move |i,body| {
            if i==0 {
                let context:Value=serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
                assert_eq!(context["currentDate"],today);
                assert!(chrono::DateTime::parse_from_rfc3339(context["currentTime"].as_str().unwrap()).is_ok());
                return call("list_activity",json!({"startDate":today,"endDate":today}),"timeline");
            }
            let tool=body["messages"].as_array().unwrap().last().unwrap();
            let timeline:Value=serde_json::from_str(tool["content"].as_str().unwrap()).unwrap();
            let event=timeline["events"].as_array().unwrap().iter().find(|e|e["kind"]=="work_log").unwrap();
            let source=event["source"]["sourceId"].as_str().unwrap();
            json!({"role":"assistant","content":json!({"answer":format!("Released the sync pipeline. [{source}]"),"citations":[{"sourceId":source,"quote":"Released the sync pipeline.","imageIds":[]}],"draft":{"title":"","body":"","linkIds":[]}}).to_string()})
        }).await;
        super::super::settings::save_provider(&app.settings_path,&json!({"base_url":base,"model":"fixture","api_key":"fixture"})).unwrap();
        let result=execute(&app,"wiki.turn",&json!({"sessionId":Uuid::new_v4().to_string(),"turnId":Uuid::new_v4().to_string(),"message":"What happened today?","mode":"ask"})).await;
        assert_eq!(result.status,200,"{}",result.body);
        let citation=&result.body["result"]["citations"][0];
        assert_eq!(citation["kind"],"activity");
        assert_eq!(citation["activity"]["text"],"Released the sync pipeline.");
        assert_eq!(citation["activity"]["taskId"],"timeline-task");
        assert_eq!(result.body["result"]["graph"]["nodes"],json!([]));
        assert_eq!(server.await.unwrap().len(),2);
    }

    #[tokio::test]
    async fn controller_recovers_non_json_final_without_repeating_tools() {
        let (_tmp, app, _) = fixture(None);
        let (base, server) = mock_server(3, move |i, body| {
            if i == 0 {
                return call("search_wiki", json!({"queries":["policy"]}), "c1");
            }
            let messages = body["messages"].as_array().unwrap();
            let tool = messages.last().unwrap();
            assert_eq!(tool["tool_call_id"], "c1");
            if i == 1 {
                return json!({"role":"assistant","content":"Written finance approval is required."});
            }
            assert!(messages[0]["content"].as_str().unwrap().contains("Output formatting correction"));
            assert!(body.get("tools").is_none());
            let result: Value = serde_json::from_str(tool["content"].as_str().unwrap()).unwrap();
            let source = result["documents"].as_array().unwrap().iter().find(|d|d["path"] == "policy.md").unwrap();
            let source_id = source["sourceId"].as_str().unwrap();
            let answer = json!({"answer":format!("Get approval [{source_id}]."),"citations":[{"sourceId":source_id,"quote":"Written finance approval is required before booking or payment.","imageIds":[]}],"draft":{"title":"","body":"","linkIds":[]}});
            json!({"role":"assistant","content":format!("```json\n{answer}\n```")})
        }).await;
        super::super::settings::save_provider(
            &app.settings_path,
            &json!({"base_url":base,"model":"fixture","api_key":"fixture"}),
        )
        .unwrap();
        let result = execute(&app,"wiki.turn",&json!({"sessionId":Uuid::new_v4().to_string(),"turnId":Uuid::new_v4().to_string(),"message":"What is the approval policy?","mode":"ask"})).await;
        assert_eq!(result.status, 200, "{}", result.body);
        assert_eq!(
            result.body["result"]["citations"].as_array().unwrap().len(),
            1
        );
        assert_eq!(server.await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn controller_repairs_invalid_citation_without_repeating_retrieval() {
        let (_tmp,app,_)=fixture(None);
        let (base,server)=mock_server(3,move |i,body| {
            if i==0{return call("search_wiki",json!({"queries":["policy"]}),"c1");}
            let messages=body["messages"].as_array().unwrap();
            let tool:Value=serde_json::from_str(messages.last().unwrap()["content"].as_str().unwrap()).unwrap();
            let source=tool["documents"].as_array().unwrap().iter().find(|d|d["path"]=="policy.md").unwrap()["sourceId"].as_str().unwrap();
            if i==2 {assert!(body.get("tools").is_none());assert!(messages[0]["content"].as_str().unwrap().contains("Final validation correction"));}
            json!({"role":"assistant","content":json!({"answer":format!("Get approval [{source}]."),"citations":[{"sourceId":source,"quote":if i==1{"invented quotation"}else{"Written finance approval is required before booking or payment."},"imageIds":[]}],"draft":{"title":"","body":"","linkIds":[]}}).to_string()})
        }).await;
        super::super::settings::save_provider(&app.settings_path,&json!({"base_url":base,"model":"fixture","api_key":"fixture"})).unwrap();
        let result=execute(&app,"wiki.turn",&json!({"sessionId":Uuid::new_v4().to_string(),"turnId":Uuid::new_v4().to_string(),"message":"What is the approval policy?","mode":"ask"})).await;
        assert_eq!(result.status,200,"{}",result.body);
        assert_eq!(result.body["result"]["citations"][0]["quote"],"Written finance approval is required before booking or payment.");
        assert_eq!(server.await.unwrap().len(),3);
    }

    #[tokio::test]
    async fn controller_fails_closed_after_one_format_retry() {
        let catalog: Vec<Value> =
            serde_yaml::from_str(include_str!("../../../wiki-tool-contracts.yaml")).unwrap();
        let policy = crate::agents::workflow::LoopPolicy {
            until: crate::agents::workflow::LoopEnd::FinalAnswer,
            max_rounds: 6,
            max_tool_calls: 8,
        };
        let (base, server) = mock_server(
            2,
            move |_, _| json!({"role":"assistant","content":"Here is some prose {not a contract}"}),
        )
        .await;
        let ctl = AgentController::new(
            reqwest::Client::new(),
            base,
            "fixture".into(),
            "fixture".into(),
        );
        let result = ctl
            .run_tool_loop(
                "wiki_chat",
                json!({"message":"x","mode":"ask","locale":"en","history":[]}),
                policy,
                &catalog,
                |_: &str, _: Value| panic!("must not dispatch"),
                |_| {},
            )
            .await;
        assert!(result.unwrap_err().starts_with("invalid_agent_output:"));
        assert_eq!(server.await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn controller_rejects_undeclared_tools_invalid_arguments_and_schema() {
        let catalog: Vec<Value> =
            serde_yaml::from_str(include_str!("../../../wiki-tool-contracts.yaml")).unwrap();
        let policy = crate::agents::workflow::LoopPolicy {
            until: crate::agents::workflow::LoopEnd::FinalAnswer,
            max_rounds: 2,
            max_tool_calls: 1,
        };
        for response in [
            call("write_file", json!({"path":"a"}), "c1"),
            call("search_wiki", json!({"queries":[]}), "c1"),
            json!({"role":"assistant","content":"{}"}),
        ] {
            let (base, server) = mock_server(1, move |_, _| response.clone()).await;
            let ctl = AgentController::new(
                reqwest::Client::new(),
                base,
                "fixture".into(),
                "fixture".into(),
            );
            let mut executed = 0;
            let r = ctl
                .run_tool_loop(
                    "wiki_chat",
                    json!({"message":"x","mode":"ask","locale":"en","history":[]}),
                    policy,
                    &catalog,
                    |_: &str, _: Value| {
                        executed += 1;
                        Ok((json!({}), vec![]))
                    },
                    |_| {},
                )
                .await;
            server.await.unwrap();
            assert!(r.is_err());
            assert_eq!(executed, 0);
        }
        let (base, server) = mock_server(2, move |_, _| {
            call("search_wiki", json!({"queries":["q"]}), "c1")
        })
        .await;
        let ctl = AgentController::new(
            reqwest::Client::new(),
            base,
            "fixture".into(),
            "fixture".into(),
        );
        let mut executed = 0;
        let r = ctl
            .run_tool_loop(
                "wiki_chat",
                json!({"message":"x","mode":"ask","locale":"en","history":[]}),
                policy,
                &catalog,
                |_: &str, _: Value| {
                    executed += 1;
                    Ok((json!({}), vec![]))
                },
                |_| {},
            )
            .await;
        let requests = server.await.unwrap();
        assert!(requests[1].get("tools").is_none());
        assert!(r.is_err());
        assert_eq!(executed, 1);
    }
    #[tokio::test]
    #[ignore = "opt-in synthetic contextual chat and attachment evaluation"]
    async fn live_contextual_chat_evaluation() {
        let base=std::env::var("BENCH_PROVIDER_URL").unwrap();
        assert!(base.starts_with("http://127.0.0.1:"));
        let model=std::env::var("BENCH_PROVIDER_MODEL").unwrap();
        let key=std::env::var("BENCH_PROVIDER_KEY").unwrap();
        let (_tmp,app,_)=fixture(None);seed_recent_activity(&app);
        super::super::settings::save_provider(&app.settings_path,&json!({"base_url":base,"model":model,"api_key":key,"request_timeout_seconds":90})).unwrap();
        let id=Uuid::new_v4().to_string();
        let start=std::time::Instant::now();
        let response=execute(&app,"wiki.turn",&json!({"sessionId":Uuid::new_v4().to_string(),"turnId":id,"message":"첨부한 테스트 결과를 기준으로 방금 수행한 작업을 현재 Task 작업로그에 남겨줘. 다음 할 일도 한 줄 추천해줘.","mode":"ask","screenContext":{"view":"workbench","taskId":"timeline-task"},"attachments":[{"name":"test-result.txt","mediaType":"text/plain","data":STANDARD.encode("Executed 3 sync tests. All 3 passed. Production rollout not yet performed.")}]})).await;
        println!("CONTEXT_CHAT_EVAL {}",json!({"model":model,"elapsedMs":start.elapsed().as_millis(),"status":response.status,"answer":response.body["result"]["answer"],"workLog":response.body["result"]["workLog"]}));
        assert_eq!(response.status,200,"{}",response.body);
        assert_eq!(response.body["result"]["workLog"]["taskId"],"timeline-task");
        assert!(response.body["result"]["workLog"]["body"].as_str().is_some_and(|s|s.contains('3')));
        assert!(response.body["result"]["workLog"]["savedEntryId"].is_null());
    }

    #[tokio::test]
    #[ignore = "opt-in live model evaluation on synthetic Wiki fixtures only"]
    async fn live_wiki_chat_evaluation() {
        let base = std::env::var("BENCH_PROVIDER_URL").expect("local provider URL");
        assert!(base.starts_with("http://127.0.0.1:"));
        let model = std::env::var("BENCH_PROVIDER_MODEL").expect("model required");
        let key = std::env::var("BENCH_PROVIDER_KEY").expect("provider key required");
        let model_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/embedding-model");
        let (_tmp, app, fixture) = fixture(Some(&model_dir));
        super::super::settings::save_provider(
            &app.settings_path,
            &json!({"base_url":base,"model":model,"api_key":key,"request_timeout_seconds":90}),
        )
        .unwrap();
        let variant = std::env::var("BENCH_WIKI_PROFILE").unwrap_or_else(|_| "default".into());
        if variant == "low" {
            fs::write(app.settings_path.parent().unwrap().join("agents.conf"),"version: 3\nprofiles:\n  wiki_low:\n    extends: default\n    agents:\n      wiki_chat: wiki_chat_low_effort_workflow\n").unwrap();
            super::super::settings::save_agent_profile(
                &app.settings_path,
                &json!({"agentProfile":"wiki_low"}),
            )
            .unwrap();
        }
        let session = Uuid::new_v4().to_string();
        let mut cases = if std::env::var("BENCH_WIKI_SCOPES_ONLY").as_deref()==Ok("1"){vec![]}else{fixture["cases"].as_array().unwrap().clone()};
        if std::env::var("BENCH_WIKI_FOLLOWUPS").as_deref() == Ok("1") {
            let extra: Value = serde_json::from_str(include_str!("../../../tests/evals/wiki-chat-json-recovery.json")).unwrap();
            cases.extend(extra["cases"].as_array().unwrap().iter().cloned());
        }
        if std::env::var("BENCH_WIKI_TIMELINE").as_deref() == Ok("1") {
            seed_recent_activity(&app);
            let extra:Value=serde_json::from_str(include_str!("../../../tests/evals/wiki-chat-timeline.json")).unwrap();
            cases.extend(extra["cases"].as_array().unwrap().iter().cloned());
        }
        if std::env::var("BENCH_WIKI_SCOPES").as_deref()==Ok("1") {
            if std::env::var("BENCH_WIKI_TIMELINE").as_deref()!=Ok("1"){seed_recent_activity(&app);}
            let extra:Value=serde_json::from_str(include_str!("../../../tests/evals/wiki-chat-scopes.json")).unwrap();
            cases.extend(extra["cases"].as_array().unwrap().iter().cloned());
        }
        for case in &cases {
            let start = std::time::Instant::now();
            let id = Uuid::new_v4().to_string();
            let case_session = if case["caseId"] == "wiki_chat.text" {
                Uuid::new_v4().to_string()
            } else {
                session.clone()
            };
            let mut payload = json!({"sessionId":case_session,"turnId":id,"mode":case["mode"],"message":case["message"]});
            if let Some(scope)=case.get("scope"){payload["scope"]=scope.clone();}
            let mut trace = Vec::new();
            let response = tokio::time::timeout(
                std::time::Duration::from_secs(180),
                execute_with_progress(&app, "wiki.turn", &payload, &mut |event| {
                    trace.push(json!({"elapsedMs":start.elapsed().as_millis(),"event":event}))
                }),
            )
            .await;
            let (status, body) = match response {
                Ok(v) => (v.status, v.body),
                Err(_) => (408, json!({"detail":"timeout"})),
            };
            println!(
                "WIKI_EVAL {}",
                json!({"caseId":case["caseId"],"model":model,"profile":variant,"elapsedMs":start.elapsed().as_millis(),"status":status,"trace":trace,"output":body})
            );
            if status == 200 && case["mode"] == "add" && body["result"]["draft"].is_object() {
                let saved = execute(&app, "wiki.save", &json!({"turnId":id})).await;
                println!(
                    "WIKI_EVAL_SAVE {}",
                    json!({"status":saved.status,"indexed":saved.body["indexed"]})
                );
            }
        }
    }
    #[test]
    fn addon_paths_follow_source_topic_and_preserve_unicode() {
        assert_eq!(addon_topic(&json!({"links":[]})), "General");
        assert_eq!(addon_topic(&json!({"links":[{"path":"Knowledge/Engineering/Rust.md","title":"Rust"}]})), "Engineering");
        assert_eq!(addon_topic(&json!({"links":[{"path":"Knowledge/Add-ons/Engineering/Extra.md","title":"Extra"}]})), "Engineering");
        assert_eq!(addon_topic(&json!({"links":[{"path":"Architecture/Agent.md","title":"Agent"}]})), "Architecture");
        assert_eq!(addon_topic(&json!({"links":[{"path":"policy.md","title":"회의: 정책"}]})), "회의 정책");
    }
    #[test]
    fn addon_titles_are_unique_and_retries_do_not_overwrite() {
        let (_tmp, app, _) = fixture(None);
        let key = root_key(&app.vault).unwrap();
        let dir = safe_dir(&app.vault, &["Knowledge", "Add-ons", "General"]).unwrap();
        fs::write(dir.join("회의 메모.md"), "user original").unwrap();
        let session = Uuid::new_v4().to_string();
        let result = json!({"answer":"Test answer","citations":[],"queries":[],"draft":{"title":"회의: 메모","body":"결정 내용","links":[]},"graph":{"nodes":[],"edges":[]}});
        let first = Uuid::new_v4().to_string();
        let second = Uuid::new_v4().to_string();
        for id in [&first,&second] {
            persist_answer(&app, &key, AnswerRecord { session:&session, turn_id:id, message:"질문", mode:"add", created:"2026-12-30T19:00:00Z", result:&result }, "ko").unwrap();
        }
        let one = save(&app,&key,&json!({"turnId":first})).unwrap();
        assert_eq!(one["path"], "Knowledge/Add-ons/General/회의 메모 (2).md");
        let retry = save(&app,&key,&json!({"turnId":first})).unwrap();
        assert_eq!(retry["path"],one["path"]);
        let two = save(&app,&key,&json!({"turnId":second})).unwrap();
        assert_eq!(two["path"], "Knowledge/Add-ons/General/회의 메모 (3).md");
        assert_eq!(fs::read_to_string(dir.join("회의 메모.md")).unwrap(),"user original");
        let saved=fs::read_to_string(app.vault.join(one["path"].as_str().unwrap())).unwrap();
        assert!(saved.contains("type: knowledge_add_on"));
        assert!(saved.contains(&first));
        // Simulate an interruption after the file was written but before DB commit.
        assert_eq!(addon_filename(&dir,"회의: 메모",&first,&saved).unwrap(),"회의 메모 (2).md");
        assert!(addon_filename(&dir,"회의: 메모",&first,"different content").is_err());
    }
    #[test]
    fn evidence_scope_and_original_preservation() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("vault");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("a.md"), "# A\n[[b]]\n\n```\n[[hidden]]\n```").unwrap();
        fs::write(root.join("b.md"), "# B").unwrap();
        fs::write(root.join("hidden.md"), "# Hidden").unwrap();
        let g = graph(&root, None, &["a.md".into()]).unwrap();
        assert_eq!(g["edges"], json!([{"from":"a.md","to":"b.md"}]));
        let dir = safe_dir(&root, &["Knowledge", "Add-ons", "General"]).unwrap();
        create_exclusive(&dir, "wiki-1.md", "new").unwrap();
        assert!(create_exclusive(&dir, "wiki-1.md", "overwrite").is_err());
        assert_eq!(fs::read_to_string(dir.join("wiki-1.md")).unwrap(), "new");
        assert_eq!(fs::read_to_string(root.join("b.md")).unwrap(), "# B");
    }
    #[test]
    fn citation_must_be_issued_and_verbatim() {
        let tmp = tempfile::tempdir().unwrap();
        let semantic = SemanticEngine::new(None);
        let mut e = Evidence::new(tmp.path(), tmp.path(), &semantic);
        e.searched = true;
        fs::write(tmp.path().join("a.md"), "real text").unwrap();
        let hash = vault::read(tmp.path(), "a.md", "en").unwrap()["source_hash"]
            .as_str()
            .unwrap()
            .to_owned();
        e.sources.push(Source {
            id: "S1".into(),
            path: "a.md".into(),
            title: "A".into(),
            hash,
            excerpts: vec!["real text".into()],
            dates: Value::Null,
            activity: None,
        });
        assert!(e.finish(json!({"answer":"bad","citations":[{"sourceId":"S1","quote":"made up","imageIds":[]}],"draft":{"title":"","body":"","linkIds":[]}})).is_err());
        assert!(e
            .dispatch("read_image", json!({"imageId":"forged"}))
            .unwrap()
            .0["error"]
            .is_string());
    }
}
