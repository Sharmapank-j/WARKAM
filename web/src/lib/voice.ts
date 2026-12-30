export interface VoiceSettings {
  enabled: boolean;
  autoSend: boolean;
  continuous: boolean;
  autoSpeak: boolean;
  consentGranted: boolean;
  language: string;
  voiceURI: string;
  rate: number;
  pitch: number;
  volume: number;
  wakePhrase: string;
}

export const DEFAULT_VOICE_SETTINGS: VoiceSettings = {
  enabled: true,
  autoSend: false,
  continuous: false,
  autoSpeak: false,
  consentGranted: false,
  language: "en-US",
  voiceURI: "",
  rate: 1.0,
  pitch: 1.0,
  volume: 1.0,
  wakePhrase: "",
};

export const VOICE_LANGUAGES: Array<{ code: string; label: string }> = [
  { code: "en-US", label: "English (US)" },
  { code: "en-IN", label: "English (India)" },
  { code: "en-GB", label: "English (UK)" },
  { code: "hi-IN", label: "Hindi (India)" },
  { code: "es-ES", label: "Spanish" },
  { code: "fr-FR", label: "French" },
  { code: "de-DE", label: "German" },
  { code: "ja-JP", label: "Japanese" },
  { code: "zh-CN", label: "Chinese (Mandarin)" },
];

export function isSttSupported(): boolean {
  return (
    typeof window !== "undefined" &&
    ("SpeechRecognition" in window || "webkitSpeechRecognition" in window)
  );
}

export function isTtsSupported(): boolean {
  return typeof window !== "undefined" && "speechSynthesis" in window;
}

export function listSpeechVoices(): SpeechSynthesisVoice[] {
  if (!isTtsSupported()) return [];
  try {
    return window.speechSynthesis.getVoices();
  } catch {
    return [];
  }
}

export function sanitizeForSpeech(raw: string): string {
  return raw
    .replace(/```[\s\S]*?```/g, " Code block omitted. ")
    .replace(/`([^`]+)`/g, "$1")
    .replace(/https?:\/\/\S+/g, "link")
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replace(/[#*_>~|]+/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, 1200);
}

export function stopSpeaking(): void {
  if (!isTtsSupported()) return;
  try {
    window.speechSynthesis.cancel();
  } catch {
    // Ignore synth cancel errors on restricted WebViews.
  }
}

export function speakText(
  raw: string,
  settings: VoiceSettings,
  onEnd?: () => void
): boolean {
  if (!isTtsSupported() || !settings.enabled) return false;
  const text = sanitizeForSpeech(raw);
  if (!text) return false;
  try {
    window.speechSynthesis.cancel();
    const utter = new SpeechSynthesisUtterance(text);
    utter.lang = settings.language || "en-US";
    utter.rate = Math.max(0.7, Math.min(1.8, settings.rate || 1.0));
    utter.pitch = Math.max(0.7, Math.min(1.4, settings.pitch || 1.0));
    utter.volume = Math.max(0, Math.min(1, settings.volume ?? 1.0));
    if (settings.voiceURI) {
      const match = listSpeechVoices().find((v) => v.voiceURI === settings.voiceURI);
      if (match) utter.voice = match;
    }
    if (onEnd) {
      utter.onend = onEnd;
      utter.onerror = onEnd;
    }
    window.speechSynthesis.speak(utter);
    return true;
  } catch {
    return false;
  }
}
