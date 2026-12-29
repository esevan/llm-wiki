---
name: image-summary
description: LLM Wiki image summary operation.
---
Summarize the visible work evidence in the attached image, including relevant text, UI states, and errors. Do not invent details that are not visible. Write the ko summary in Korean and the en summary in English with equivalent meaning. Return JSON only with exactly this shape: {"ko":{"summary":string},"en":{"summary":string}}.
