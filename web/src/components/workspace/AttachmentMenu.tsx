import { useEffect, useRef, useState } from "react";
import { Camera, FileText, Film, Images, Music, MonitorUp, Plus } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";

interface Props {
  open: boolean;
  close: () => void;
  pick: (types: string, video?: boolean) => void;
  capture: (source: "camera" | "screen") => void;
  imageCount: number;
}

export function AttachmentMenu({open, close, pick, capture, imageCount}: Props) {
  const full = imageCount >= 3;
  const options = [
    { icon: Images, name: "Photos and images", hint: "JPEG, PNG or WebP · " + imageCount + " of 3 selected",
      choose: () => pick("image/jpeg,image/png,image/webp"), disabled: full },
    { icon: FileText, name: "Documents and text", hint: "PDF text, notes, code, CSV or subtitles",
      choose: () => pick(".pdf,.txt,.md,.json,.csv,.srt,.vtt,.log,.rs,.py,.ts,.tsx,.js,.jsx,.css,.html,.yaml,.yml,.toml,text/*") },
    { icon: Film, name: "Choose video frames", hint: "Preview locally and attach still images",
      choose: () => pick("video/*", true), disabled: full },
    { icon: Music, name: "Audio or video details", hint: "File metadata only · up to 10 MB",
      choose: () => pick("audio/*,video/*") },
    ...(typeof navigator.mediaDevices?.getUserMedia === "function" && !/; wv\)/.test(navigator.userAgent)
      ? [{ icon: Camera, name: "Camera", hint: "Preview and choose a photo", choose: () => capture("camera"), disabled: full }] : []),
    ...(typeof navigator.mediaDevices?.getDisplayMedia === "function"
      ? [{ icon: MonitorUp, name: "Screen", hint: "Share a single frame", choose: () => capture("screen"), disabled: full }] : []),
  ];
  return <Dialog open={open} onOpenChange={v => { if (!v) close(); }}>
    <DialogContent className="max-w-md">
      <DialogHeader>
        <DialogTitle>Add to chat</DialogTitle>
        <DialogDescription>Review attachments before sending. Images require a local vision model.</DialogDescription>
      </DialogHeader>
      <div className="space-y-1">
        {options.map(({icon: Icon, name, hint, choose, disabled}) =>
          <button type="button" key={name} disabled={disabled}
            className="flex w-full items-center gap-3 rounded-xl p-2.5 text-left transition-colors hover:bg-accent/10 focus-visible:bg-accent/10 disabled:opacity-45"
            onClick={() => {close(); choose();}}>
            <span className="grid h-10 w-10 shrink-0 place-items-center rounded-xl bg-accent/10 text-accent"><Icon className="h-5 w-5"/></span>
            <span className="min-w-0"><span className="block text-sm font-medium">{name}</span>
              <span className="block text-xs leading-relaxed text-muted">{hint}</span></span>
          </button>)}
      </div>
    </DialogContent>
  </Dialog>;
}

export function VideoFrames({file, count, close, attach}: {
  file: File; count: number; close: () => void; attach: (file: File) => Promise<void>;
}) {
  const player = useRef<HTMLVideoElement>(null);
  const [ready, setReady] = useState(false);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    const el = player.current;
    if (!el) return;
    const url = URL.createObjectURL(file);
    el.src = url;
    return () => {
      el.pause();
      el.removeAttribute("src");
      el.load();
      URL.revokeObjectURL(url);
    };
  }, [file]);
  async function addFrame() {
    const el = player.current;
    if (!el || !el.videoWidth || !el.videoHeight || el.seeking || working || count >= 3) return;
    el.pause();
    setWorking(true);
    setError("");
    try {
      const canvas = document.createElement("canvas");
      const scale = Math.min(1, 1600 / Math.max(el.videoWidth, el.videoHeight));
      canvas.width = Math.max(1, Math.round(el.videoWidth * scale));
      canvas.height = Math.max(1, Math.round(el.videoHeight * scale));
      const ctx = canvas.getContext("2d");
      if (!ctx) throw Error("Frame capture unavailable.");
      ctx.drawImage(el, 0, 0, canvas.width, canvas.height);
      const name = "frame-" + el.currentTime.toFixed(2) + "s.jpg";
      const blob = await new Promise<Blob | null>(resolve => canvas.toBlob(resolve,"image/jpeg",0.92));
      if (!blob) throw Error("Could not capture a frame.");
      if (player.current === el) await attach(new File([blob], name, {type:"image/jpeg"}));
    } catch (e) { setError(e instanceof Error ? e.message : "Frame capture failed."); }
    finally { setWorking(false); }
  }
  return <Dialog open onOpenChange={v => { if (!v) close(); }}>
    <DialogContent className="max-w-xl">
      <DialogHeader>
        <DialogTitle>Choose video frames</DialogTitle>
        <DialogDescription>Move to a scene and add a still. The video and audio stay on this device.</DialogDescription>
      </DialogHeader>
      <video ref={player} controls playsInline muted preload="auto" aria-label="Local video preview"
        className="max-h-[42dvh] w-full rounded-xl bg-black"
        onLoadedData={() => setReady(true)} onSeeking={() => setReady(false)} onSeeked={() => setReady(true)}
        onError={() => {setReady(false); setError("This device could not play the video. Try an MP4 or WebM file.");}}/>
      {error && <p role="alert" className="text-xs text-danger">{error}</p>}
      <div className="flex flex-wrap items-center gap-2">
        <span role="status" className="mr-auto text-xs text-muted">{count} of 3 images</span>
        <Button disabled={!ready || working || count >= 3} onClick={() => void addFrame()}><Plus className="h-4 w-4"/>Add frame</Button>
        <Button variant="default" onClick={close} disabled={working}>Done</Button>
      </div>
    </DialogContent>
  </Dialog>;
}
