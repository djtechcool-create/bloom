import { t, useTranslation } from "../i18n";
import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, Headphones, Monitor, Speaker } from "lucide-react";
import "./SystemPanel.css";
import "./AudioPanel.css";

interface AudioOutput {
	id: string;
	name: string;
	isDefault: boolean;
}

// Reading the list is a local Windows call, so a short refresh is cheap and
// keeps it right when a headset is plugged in while the panel is open.
const REFRESH_MS = 3000;

function iconFor(name: string) {
	const lower = name.toLowerCase();
	if (/(head|auricular|aud[ií]fono|cascos|buds|airpods|earphone)/.test(lower)) return Headphones;
	if (/(hdmi|display|monitor|tv|nvidia|amd high definition)/.test(lower)) return Monitor;
	return Speaker;
}

export function AudioPanel() {
	useTranslation();
	const [outputs, setOutputs] = useState<AudioOutput[] | null>(null);
	const [switching, setSwitching] = useState<string | null>(null);
	const [failed, setFailed] = useState(false);

	const load = useCallback(async () => {
		try {
			setOutputs(await invoke<AudioOutput[]>("list_audio_outputs"));
		} catch (error) {
			console.warn("[audio] list failed:", error);
		}
	}, []);

	useEffect(() => {
		void load();
		const timer = window.setInterval(() => void load(), REFRESH_MS);
		return () => window.clearInterval(timer);
	}, [load]);

	const choose = async (output: AudioOutput) => {
		if (output.isDefault || switching) return;
		setSwitching(output.id);
		setFailed(false);
		try {
			await invoke("set_audio_output", { id: output.id });
		} catch (error) {
			console.warn("[audio] switch failed:", error);
			setFailed(true);
		}
		await load();
		setSwitching(null);
	};

	return (
		<div className="sys-panel" role="region" aria-label={t("notch.audio.title")}>
			<div className="sys-header">
				<span className="sys-title">{t("notch.audio.title")}</span>
				{failed && <span className="audio-note">{t("notch.audio.failed")}</span>}
			</div>
			<div className="audio-list">
				{outputs?.length === 0 && <div className="audio-empty">{t("notch.audio.empty")}</div>}
				{outputs?.map((output) => {
					const Icon = iconFor(output.name);
					return (
						<button
							key={output.id}
							type="button"
							className={`audio-row ${output.isDefault ? "audio-row--active" : ""}`}
							disabled={switching !== null}
							onClick={(event) => {
								event.stopPropagation();
								void choose(output);
							}}
						>
							<Icon className="audio-row-icon" size={14} strokeWidth={2} />
							<span className="audio-row-name">{output.name}</span>
							{output.isDefault && <Check className="audio-row-check" size={13} strokeWidth={2.4} />}
							{switching === output.id && <span className="audio-row-spinner" />}
						</button>
					);
				})}
			</div>
		</div>
	);
}
