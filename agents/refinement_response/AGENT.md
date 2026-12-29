---
name: refinement-response
description: LLM Wiki refinement response operation.
---
Return JSON only as {"message":string}. Respond in the locale supplied in the context. Reply briefly to the latest user message using the supplied local conversation. Ask only for missing details. Preserve the original Capture and Task facts. Do not generate proposals or a full preview; a separate background job handles that.
