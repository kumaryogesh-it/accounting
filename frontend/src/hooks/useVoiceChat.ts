import { useCallback, useEffect, useRef, useState } from "react";
import type { LocaleKey } from "../localization/translations";

interface SpeechRecognitionAlternativeLike {
  transcript: string;
  confidence: number;
}

interface SpeechRecognitionResultLike {
  isFinal: boolean;
  length: number;
  [index: number]: SpeechRecognitionAlternativeLike;
}

interface SpeechRecognitionEventLike extends Event {
  resultIndex: number;
  results: {
    length: number;
    [index: number]: SpeechRecognitionResultLike;
  };
}

interface SpeechRecognitionErrorEventLike extends Event {
  error: string;
}

export interface SpeechRecognitionInstance {
  lang: string;
  continuous: boolean;
  interimResults: boolean;
  maxAlternatives: number;
  onstart: (() => void) | null;
  onresult: ((event: SpeechRecognitionEventLike) => void) | null;
  onerror: ((event: SpeechRecognitionErrorEventLike) => void) | null;
  onend: (() => void) | null;
  start: () => void;
  stop: () => void;
  abort: () => void;
}

type SpeechRecognitionCtor = new () => SpeechRecognitionInstance;

interface WindowWithSpeech extends Window {
  SpeechRecognition?: SpeechRecognitionCtor;
  webkitSpeechRecognition?: SpeechRecognitionCtor;
}

const LOCALE_TO_BCP47: Record<LocaleKey, string> = {
  en: "en-US",
  ar: "ar-SA",
  es: "es-ES",
  fr: "fr-FR",
  hi: "hi-IN",
};

function getSpeechRecognitionCtor(): SpeechRecognitionCtor | null {
  if (typeof window === "undefined") return null;
  const w = window as WindowWithSpeech;
  return w.SpeechRecognition ?? w.webkitSpeechRecognition ?? null;
}

function getSpeechSynthesisApi(): SpeechSynthesis | null {
  if (typeof window === "undefined" || !("speechSynthesis" in window)) {
    return null;
  }
  return window.speechSynthesis;
}

export function useVoiceChat(locale: LocaleKey) {
  const speechSupported = Boolean(getSpeechRecognitionCtor());
  const ttsSupported = Boolean(getSpeechSynthesisApi());

  const [isListening, setIsListening] = useState(false);
  const [interimTranscript, setInterimTranscript] = useState("");
  const [isSpeaking, setIsSpeaking] = useState(false);
  const [speakingMessageId, setSpeakingMessageId] = useState<string | null>(null);
  const [voiceError, setVoiceError] = useState<string | null>(null);

  const recognitionRef = useRef<SpeechRecognitionInstance | null>(null);
  const bcp47 = LOCALE_TO_BCP47[locale] ?? "en-US";

  const stopSpeaking = useCallback(() => {
    const synth = getSpeechSynthesisApi();
    if (synth) {
      synth.cancel();
    }
    setIsSpeaking(false);
    setSpeakingMessageId(null);
  }, []);

  const stopListening = useCallback(() => {
    const rec = recognitionRef.current;
    if (rec) {
      recognitionRef.current = null;
      try {
        rec.stop();
      } catch {
        // Ignore stop errors if already ended
      }
    }
    setIsListening(false);
    setInterimTranscript("");
  }, []);

  useEffect(() => {
    return () => {
      const rec = recognitionRef.current;
      if (rec) {
        recognitionRef.current = null;
        try {
          rec.abort();
        } catch {
          // Ignore unmount abort errors
        }
      }
      const synth = getSpeechSynthesisApi();
      if (synth) {
        synth.cancel();
      }
    };
  }, []);

  const speak = useCallback(
    (text: string, messageId?: string) => {
      const cleaned = text.trim();
      if (!cleaned) return;
      const synth = getSpeechSynthesisApi();
      if (!synth) {
        setVoiceError("Audio playback is not supported in this browser.");
        return;
      }
      setVoiceError(null);
      synth.cancel();

      if (typeof SpeechSynthesisUtterance === "undefined") {
        setVoiceError("Audio playback is unavailable in this environment.");
        return;
      }

      const utterance = new SpeechSynthesisUtterance(cleaned);
      utterance.lang = bcp47;
      utterance.rate = 1.02;
      utterance.onstart = () => {
        setIsSpeaking(true);
        setSpeakingMessageId(messageId ?? null);
      };
      utterance.onend = () => {
        setIsSpeaking(false);
        setSpeakingMessageId(null);
      };
      utterance.onerror = () => {
        setIsSpeaking(false);
        setSpeakingMessageId(null);
      };
      synth.speak(utterance);
    },
    [bcp47]
  );

  const startListening = useCallback(
    (opts: {
      onInterim?: (text: string) => void;
      onFinal: (finalText: string) => void;
    }) => {
      const Ctor = getSpeechRecognitionCtor();
      if (!Ctor) {
        setVoiceError(
          "Voice dictation is not supported in this browser. Please use Chrome, Edge, or Safari."
        );
        return;
      }

      stopSpeaking();
      if (recognitionRef.current) {
        stopListening();
        return;
      }

      setVoiceError(null);
      setInterimTranscript("");

      const recognition = new Ctor();
      recognition.lang = bcp47;
      recognition.continuous = false;
      recognition.interimResults = true;
      recognition.maxAlternatives = 1;

      let committedFinal = "";
      let delivered = false;

      recognition.onstart = () => {
        setIsListening(true);
      };

      recognition.onresult = (event) => {
        let interim = "";
        let finalChunk = "";
        for (let i = event.resultIndex; i < event.results.length; i += 1) {
          const result = event.results[i];
          const text = result[0]?.transcript ?? "";
          if (result.isFinal) {
            finalChunk += text;
          } else {
            interim += text;
          }
        }
        if (finalChunk.trim()) {
          committedFinal = `${committedFinal} ${finalChunk}`.trim();
        }
        const live = [committedFinal, interim.trim()].filter(Boolean).join(" ").trim();
        setInterimTranscript(live);
        if (opts.onInterim && live) {
          opts.onInterim(live);
        }
      };

      recognition.onerror = (event) => {
        recognitionRef.current = null;
        setIsListening(false);
        setInterimTranscript("");
        if (event.error === "not-allowed" || event.error === "service-not-allowed") {
          setVoiceError("Microphone permission was denied. Allow microphone access to use Voice Mode.");
        } else if (event.error === "no-speech") {
          setVoiceError("No speech detected. Tap the microphone to speak again.");
        } else if (event.error !== "aborted") {
          setVoiceError(`Voice input error: ${event.error}`);
        }
      };

      recognition.onend = () => {
        recognitionRef.current = null;
        setIsListening(false);
        const textToSend = committedFinal.trim();
        setInterimTranscript("");
        if (textToSend && !delivered) {
          delivered = true;
          opts.onFinal(textToSend);
        }
      };

      recognitionRef.current = recognition;
      try {
        recognition.start();
      } catch {
        recognitionRef.current = null;
        setIsListening(false);
        setVoiceError("Unable to start microphone capture.");
      }
    },
    [bcp47, stopListening, stopSpeaking]
  );

  const dismissVoiceError = useCallback(() => setVoiceError(null), []);

  return {
    speechSupported,
    ttsSupported,
    isListening,
    interimTranscript,
    isSpeaking,
    speakingMessageId,
    voiceError,
    dismissVoiceError,
    startListening,
    stopListening,
    speak,
    stopSpeaking,
  };
}
