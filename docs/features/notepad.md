# Notepad

[한국어](notepad.ko.md)

Open **Notepad** in the sidebar, type, and press **Enter**. Use **Shift+Enter** for a new line. If saving fails, your input remains in the field.

LLM Wiki generates the title from the first sentence and saves your original text as Markdown under `Knowledge/Notes/`. Find it by title in **Vault search → Folders → Knowledge → Notes**; text search includes it after the normal index refresh. This uses no AI service and creates no Task. The configured Vault’s sharing and sync rules still apply.

Paste a screenshot where you want it in the text. Each paste inserts a numbered marker at the cursor (or replaces the selected text); the previews below the field show which image goes with each marker. You can paste up to eight screenshots (PNG, JPEG, GIF or WebP, 10 MB per image and 20 MB total). Delete a marker to leave that screenshot out. Enter preserves the marker positions as image embeds. The original images are stored beside the Markdown in `Knowledge/Notes/assets/`, so sync or copy that folder along with the note.

**Organize with AI & save** sends the current text and screenshots to your configured AI provider. It writes a titled Knowledge note and embeds each screenshot beside the passage it illustrates, rather than collecting the images at the end. If the model cannot organize the note or omits an image, the draft remains and Enter still saves it without AI.

The left panel opens with the most recently saved notes. Search matches titles and body text in saved Notepad notes only. On narrow windows, the search panel moves above the editor. Click a result to open an editable tab along the top; switching between tabs keeps unsaved edits. Use **Save changes** or **Cmd/Ctrl+S** to update an existing note without creating a duplicate. Existing image embeds stay in the body unless you remove them. If another app changes the note after it was opened, LLM Wiki keeps your draft and asks before overwriting. **Overwrite with my edits** replaces only the version that triggered the prompt; another change requires a fresh confirmation. Copy your edits before using **Reload saved version**, which replaces the editor with the latest disk copy.
