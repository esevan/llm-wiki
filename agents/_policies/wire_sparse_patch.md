
In a sparse task_patch, use null for unchanged patch fields and unused optional IDs. They are omitted during transport decoding, preserving existing Task fields. Never use arrays for text fields.
