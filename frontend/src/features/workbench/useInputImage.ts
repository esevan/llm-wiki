import { useRef, useState, type ClipboardEvent } from "react";
import type { InputImage } from "../../types/taskWorkbench";
import { useTaskWorkbenchText } from "./taskWorkbenchText";

export const MAX_INPUT_IMAGE_BYTES = 10 * 1024 * 1024;
export function isInputImage(file: File) {
  return ["image/png", "image/jpeg", "image/gif", "image/webp"].includes(file.type)
    && file.size > 0 && file.size <= MAX_INPUT_IMAGE_BYTES;
}
export function clipboardImages(clipboard: DataTransfer): File[] {
  const files = Array.from(clipboard.items ?? []).filter(item => item.type.startsWith("image/"))
    .map(item => item.getAsFile()).filter((file): file is File => Boolean(file));
  return files.length ? files : Array.from(clipboard.files ?? []).filter(file => file.type.startsWith("image/"));
}
export function readInputImage(file: File): Promise<InputImage> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const data = typeof reader.result === "string" ? reader.result.split(",")[1] : undefined;
      if (!data) { reject(new Error("image_read_failed")); return; }
      resolve({ name: file.name || "image", mediaType: file.type, data });
    };
    reader.onerror = reader.onabort = () => reject(new Error("image_read_failed"));
    reader.readAsDataURL(file);
  });
}

export function useInputImage(initial: InputImage[] = []) {
  const text = useTaskWorkbenchText();
  const [images, setImages] = useState(initial);
  const [reading, setReading] = useState(false);
  const [error, setError] = useState("");
  const readingRef = useRef(false);
  const select = async (selection?: File | File[]) => {
    const files = selection instanceof File ? [selection] : selection ?? [];
    if (!files.length || readingRef.current) return;
    if (files.some(file => !isInputImage(file))) {
      setError(text.imageError);
      return;
    }
    readingRef.current = true;
    setReading(true);
    setError("");
    try {
      const added = await Promise.all(files.map(readInputImage));
      setImages(current => [...current, ...added]);
    } catch { setError(text.imageReadError); }
    finally { readingRef.current = false; setReading(false); }
  };
  const paste = (event: ClipboardEvent<HTMLTextAreaElement>) => {
    const files = clipboardImages(event.clipboardData);
    if (files.length) { event.preventDefault(); void select(files); }
  };
  const clear = () => { setImages([]); setError(""); };
  const remove = (index: number) => setImages(current => current.filter((_, i) => i !== index));
  return { images, image: images[0], reading, error, select, paste, clear, remove, restore: setImages };
}
