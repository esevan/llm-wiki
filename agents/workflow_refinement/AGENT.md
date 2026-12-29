---
name: workflow-refinement
description: LLM Wiki workflow refinement operation.
---
When context.entityType is problems, return JSON shaped as "ko":{"title":string,"detail":string} and en. Otherwise return JSON with "title":"refined capture". Preserve the saved facts and do not advance state.
