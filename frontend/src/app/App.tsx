import { useCallback, useEffect, useState } from "react";

import { CompassView } from "../features/compass/CompassView";
import { OverlayLayer } from "../features/overlays/OverlayLayer";
import { NotepadView } from "../features/notepad/NotepadView";
import { ReportsView } from "../features/reports/ReportsView";
import { WikiView } from "../features/wiki/WikiView";
import type { WikiScreenContext } from "../features/wiki/wikiClient";
import { SettingsView } from "../features/settings/SettingsView";
import { WorkbenchView } from "../features/workbench/WorkbenchView";
import { VaultSetupView } from "../features/vault-setup/VaultSetupView";
import { MigrationRecoveryView } from "../features/vault-setup/MigrationRecoveryView";
import {
  chooseVault,
  getMigrationRecoveryStatus,
  getVaultSetupStatus,
  restoreMigrationBackup,
  retryMigration,
  type MigrationRecovery,
} from "../services/vaultSetupClient";
import { Sidebar } from "./Sidebar";
import { installMacEscapeGuard } from "./macEscapeGuard";
import { taskClient } from "../services/taskClient";
import type { TaskApplicationEvent } from "../types/taskWorkbench";

export type ViewId = "workbench" | "search" | "compass" | "ai-setup" | "reports" | "notepad";

export function App() {
  useEffect(() => installMacEscapeGuard(), []);
  const [activeView, setActiveView] = useState<ViewId>("workbench");
  const [wikiPopup,setWikiPopup]=useState(false);
  const [wikiContext,setWikiContext]=useState<WikiScreenContext>();
  const [wikiExpand,setWikiExpand]=useState(0);
  const [reportsVisited, setReportsVisited] = useState(false);
  const [reportTarget, setReportTarget] = useState<string>();
  const clearReportTarget = useCallback(() => setReportTarget(undefined), []);
  useEffect(() => {
    const openReport = (event: Event) => {
      const reportId = (event as CustomEvent<string>).detail;
      if (typeof reportId !== "string") return;
      setReportTarget(reportId);
      setReportsVisited(true);
      setActiveView("reports");
    };
    const openWiki = () => {setWikiPopup(false);setActiveView("search");};
    const popup=(event:Event)=>{const task=(event as CustomEvent<{taskId:string;taskTitle:string}>).detail;setWikiContext({view:"workbench",...task});setWikiPopup(true);};
    const expand=()=>{setWikiPopup(false);setWikiExpand(v=>v+1);setActiveView("search");};
    window.addEventListener("llm-wiki:popup-task-chat",popup);
    window.addEventListener("llm-wiki:expand-wiki-chat",expand);
    window.addEventListener("llm-wiki:open-report", openReport);
    window.addEventListener("llm-wiki:open-wiki-answer", openWiki);
    return () => {
      window.removeEventListener("llm-wiki:popup-task-chat",popup);
      window.removeEventListener("llm-wiki:expand-wiki-chat",expand);
      window.removeEventListener("llm-wiki:open-report", openReport);
      window.removeEventListener("llm-wiki:open-wiki-answer", openWiki);
    };
  }, []);
  const [taskApplication, setTaskApplication] = useState<TaskApplicationEvent>();
  const [vaultSetup, setVaultSetup] = useState<
    "checking" | "ready" | "required" | "choosing" | "error"
  >("checking");
  const [vaultError, setVaultError] = useState("");
  const [migrationRecovery, setMigrationRecovery] =
    useState<MigrationRecovery | null>(null);
  const [recoveryBusy, setRecoveryBusy] = useState(false);
  const vaultSetupBlocking =
    vaultSetup !== "ready" || migrationRecovery !== null;

  const checkVault = useCallback(async () => {
    setVaultSetup("checking");
    setVaultError("");
    try {
      const recovery = await getMigrationRecoveryStatus();
      if (recovery.recovery) {
        setMigrationRecovery(recovery.recovery);
        setVaultSetup("ready");
        return;
      }
      setMigrationRecovery(null);
      const status = await getVaultSetupStatus();
      setVaultSetup(status.required ? "required" : "ready");
    } catch (error) {
      setVaultError(error instanceof Error ? error.message : String(error));
      setVaultSetup("error");
    }
  }, []);

  useEffect(() => {
    void checkVault();
  }, [checkVault]);

  const selectVault = async () => {
    setVaultSetup("choosing");
    setVaultError("");
    try {
      const selected = await chooseVault();
      if (!selected) setVaultSetup("required");
    } catch (error) {
      setVaultError(error instanceof Error ? error.message : String(error));
      setVaultSetup("error");
    }
  };

  const recover = async (action: "restore" | "retry") => {
    setRecoveryBusy(true);
    setVaultError("");
    try {
      if (action === "restore") {
        const manifest = migrationRecovery?.manifestFile;
        if (!manifest) throw new Error("No verified backup is available");
        await restoreMigrationBackup(manifest);
      } else await retryMigration();
      await checkVault();
    } catch (error) {
      setVaultError(error instanceof Error ? error.message : String(error));
    } finally {
      setRecoveryBusy(false);
    }
  };

  return (
    <>
      <div className="app" inert={vaultSetupBlocking ? true : undefined}>
        <Sidebar onOpenWikiChat={()=>{setWikiContext({view:activeView});setWikiPopup(true);}} activeView={activeView} onSelectView={view=>{if(view==="reports")setReportsVisited(true);setActiveView(view);}} />
        <main>
          <WorkbenchView
            active={activeView === "workbench"}
            taskApplication={taskApplication}
            onTaskApplication={setTaskApplication}
            onPrepareKnowledgeArchive={taskClient.prepareKnowledgeArchive}
            onOrganizeKnowledgeArchive={taskClient.organizeKnowledgeArchive}
            onPublishKnowledgeArchive={taskClient.publishKnowledgeArchive}
            onKnowledgeArchiveStatus={taskClient.knowledgeArchiveStatus}
            onRetryKnowledgeArchive={taskClient.retryKnowledgeArchive}
            onRecoverKnowledgeArchive={taskClient.recoverKnowledgeArchive}
          />
          <WikiView active={activeView === "search"} popup={wikiPopup} screenContext={wikiContext} expandRevision={wikiExpand} onClosePopup={()=>setWikiPopup(false)} onExpandPopup={()=>{
            setWikiPopup(false);
            if(wikiContext?.taskId)window.dispatchEvent(new Event("llm-wiki:request-wiki-expand"));
            else {setWikiExpand(v=>v+1);setActiveView("search");}
          }} />
          {reportsVisited&&<ReportsView active={activeView === "reports"} requestedReportId={reportTarget} clearRequestedReport={clearReportTarget} />}
          <NotepadView active={activeView === "notepad"} />
          <CompassView active={activeView === "compass"} />
          <SettingsView active={activeView === "ai-setup"} />
        </main>
      </div>
      <div inert={vaultSetupBlocking ? true : undefined}>
        <OverlayLayer />
      </div>
      {vaultSetupBlocking &&
        (migrationRecovery ? (
          <MigrationRecoveryView
            recovery={migrationRecovery}
            busy={recoveryBusy}
            error={vaultError}
            onRestore={() => void recover("restore")}
            onRetry={() => void recover("retry")}
          />
        ) : (
          <VaultSetupView
            phase={vaultSetup === "ready" ? "checking" : vaultSetup}
            error={vaultError}
            onChoose={() => void selectVault()}
            onRetry={() => void checkVault()}
          />
        ))}
    </>
  );
}
