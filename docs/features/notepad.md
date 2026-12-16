# Notepad

[한국어](notepad.ko.md)

The editor uses a white canvas, with a lightly shaded active tab and thin dividers between the list and editor.

Open **Notepad** in the sidebar, type, and press **Enter** to organize with AI and save. Use **Shift+Enter** for a new line.

New and existing notes use the same title, body, and **Save** controls. **Enter** or **Cmd/Ctrl+S** saves either; **Shift+Enter** inserts a new line. Leave the title blank on a new note to have AI title it. Existing notes save manual edits in place without AI.

Notes are saved as Markdown under `Knowledge/Notes/`. New files use the local save date (YYMMDD) and title, such as `261214 Meeting notes.md`. Duplicate titles receive a numbered suffix. Editing a title does not rename a saved file, and older notes keep their original filenames. Find them in **Search vault → Folders → Knowledge → Notes**; text search includes them after the normal index refresh. No Task is created. Vault sharing and sync rules still apply.

Paste a screenshot where you want it in the text. Each paste inserts a numbered marker at the cursor (or replaces the selected text); the previews below the field show which image goes with each marker. You can paste up to eight screenshots (PNG, JPEG, GIF or WebP, 10 MB per image and 20 MB total). Delete a marker to leave that screenshot out. Use **Save without AI** to keep text and image positions as written. The original images are stored beside the Markdown in `Knowledge/Notes/assets/`, so sync or copy that folder along with the note.

On a new note, Enter sends the note and its screenshots to your configured AI provider, which organizes the title and body and embeds each image with the passage it illustrates. If AI fails or omits an image, your draft stays in the editor. **Save without AI** sends nothing to the provider and uses the beginning of the note as the title only when you leave the title blank.

The left panel groups notes by their original save date, newest first. Scroll to the bottom to load older notes, or use **Load older notes**. Search matches titles and body text in saved Notepad notes only. On narrow windows, the search panel moves above the editor. Click a result to open an editable tab along the top; switching between tabs keeps unsaved edits. Use **Save** or **Cmd/Ctrl+S** to update an existing note without creating a duplicate. Existing image embeds stay in the body unless you remove them. If another app changes the note after it was opened, LLM Wiki keeps your draft and asks before overwriting. **Overwrite with my edits** replaces only the version that triggered the prompt; another change requires a fresh confirmation. Copy your edits before using **Reload saved version**, which replaces the editor with the latest disk copy.
