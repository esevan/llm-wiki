import { describe, expect, it } from "vitest";
import type { WorkbenchSnapshot } from "../../types/taskWorkbench";
import { workbenchSearchMatches } from "./workbenchSearch";

const categories: WorkbenchSnapshot["categories"] = [{
  id:"ops", label:"운영", items:[
    {kind:"task", id:"task", taskRevision:1, state:"task", title:"Original title", detail:"Release notes",
      contentVersions:{ko:{title:"배포 일정",detail:"검증 필요"},en:{title:"Launch schedule"}}},
    {kind:"capture",id:"capture",text:"원본 메모",captureDistillation:{
      captureId:"capture",sourceRevision:"r1",sourceNumber:1,currentRevision:1,contextRevision:0,eligible:true,
      source:{text:"원본 메모",images:[]},display:{title:"정리된 제목",content:"회의 요청",context:"다음 주",explicitRequests:["예약 확인"],locale:"ko",revision:1,placeholder:false}
    }},
  ],
}];

describe("workbench card search", () => {
  it("matches raw and bilingual projected content and category with normalized terms", () => {
    for (const query of ["ＯＲＩＧＩＮＡＬ", "배포 검증", "Launch 운영", "release notes"]) {
      expect([...workbenchSearchMatches(categories, query)]).toEqual(["task:task"]);
    }
    for (const query of ["원본 메모", "정리된 제목", "회의 요청", "다음 주", "예약 확인"]) {
      expect([...workbenchSearchMatches(categories, query)]).toEqual(["capture:capture"]);
    }
    expect([...workbenchSearchMatches(categories, "운영")]).toEqual(["task:task","capture:capture"]);
    expect([...workbenchSearchMatches(categories, "   ")]).toEqual([]);
    expect([...workbenchSearchMatches(categories, "배포 회의")]).toEqual([]);
  });
});
