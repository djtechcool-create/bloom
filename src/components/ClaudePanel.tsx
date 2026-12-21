import { t, useTranslation } from "../i18n";
import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Activity, CalendarClock, RefreshCw, Timer } from "lucide-react";
import type { AgentAlert, AgentSessionItem } from "../agentAlerts";
import "./SystemPanel.css";
import "./ClaudePanel.css";

interface UsageWindow {
	used: number;
	resets_at: string | null;
}

interface ClaudeUsage {
	state: "ready" | "signIn" | "unavailable";
	fiveHour: UsageWindow | null;
	sevenDay: UsageWindow | null;
	updatedAt: number;
	stale: boolean;
}

// The backend reuses an answer for a minute, so this never asks more often.
const REFRESH_MS = 60_000;

function resetsIn(resetsAt: string | null, now: number): string | undefined {
	if (!resetsAt) return undefined;
	const at = Date.parse(resetsAt);
	if (!Number.isFinite(at)) return undefined;
	const minutes = Math.max(0, Math.round((at - now) / 60_000));
	if (minutes < 60) return t("notch.claude.resetsInMinutes", { minutes });
	const hours = Math.floor(minutes / 60);
	if (hours < 24) return t("notch.claude.resetsInHours", { hours, minutes: minutes % 60 });
	const date = new Date(at);
	return t("notch.claude.resetsOn", {
		day: date.toLocaleDateString(undefined, { weekday: "short" }),
		time: date.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })
	});
}

function UsageTile({
	icon: Icon,
	label,
	window,
	now
}: {
	icon: typeof Timer;
	label: string;
	window: UsageWindow | null | undefined;
	now: number;
}) {
	const used = window ? Math.min(100, Math.max(0, Math.round(window.used))) : null;
	return (
		<div className="sys-tile claude-tile">
			<div className="sys-tile-head">
				<Icon className="sys-tile-icon" size={11} strokeWidth={2.2} />
				<span className="sys-tile-label">{label}</span>
			</div>
			<div className="sys-tile-value">
				{used === null ? (
					"—"
				) : (
					<>
						{used}%<span className="claude-used-word">{t("notch.claude.usedWord")}</span>
					</>
				)}
			</div>
			<div className="claude-bar" aria-hidden="true">
				<div
					className={`claude-bar-fill ${used !== null && used >= 85 ? "claude-bar-fill--low" : ""}`}
					style={{ width: `${used ?? 0}%` }}
				/>
			</div>
			<div className="sys-tile-detail">{window ? resetsIn(window.resets_at, now) : " "}</div>
		</div>
	);
}

function sessionStatus(session: AgentSessionItem): string {
	if (session.kind === "working")
		return t(
			`agentActivity.${session.activity === "checking" ? "working" : (session.activity ?? "thinking")}`
		);
	return t(`agentActivity.${session.kind}`);
}

export function ClaudePanel({
	sessions,
	onForget
}: {
	sessions: readonly AgentSessionItem[];
	onForget: (entries: readonly AgentAlert[]) => void;
}) {
	useTranslation();
	const [usage, setUsage] = useState<ClaudeUsage | null>(null);
	const [now, setNow] = useState(Date.now);
	const [refreshing, setRefreshing] = useState(false);
	const alive = useRef(true);
	const timer = useRef(0);

	const load = useCallback(async (force: boolean) => {
		window.clearTimeout(timer.current);
		try {
			const next = await invoke<ClaudeUsage>("get_claude_usage", { force });
			if (!alive.current) return;
			setUsage(next);
			setNow(Date.now());
		} catch (error) {
			console.warn("[claude] usage failed:", error);
		}
		if (alive.current) timer.current = window.setTimeout(() => void load(false), REFRESH_MS);
	}, []);

	useEffect(() => {
		alive.current = true;
		void load(false);
		return () => {
			alive.current = false;
			window.clearTimeout(timer.current);
		};
	}, [load]);

	const claude = sessions.filter((session) => session.agent === "claude" && !session.ended);

	// A cancelled turn never sends its stop, so its status would stay stuck.
	// Refreshing forgets the listed sessions; a live one comes back with its
	// next event.
	const refresh = async () => {
		if (refreshing) return;
		setRefreshing(true);
		onForget(claude);
		await load(true);
		if (alive.current) setRefreshing(false);
	};
	const current = claude[0];
	const updated = usage?.updatedAt
		? new Date(usage.updatedAt).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })
		: null;
	const note =
		usage?.state === "signIn"
			? t("notch.claude.signIn")
			: usage?.stale && updated
				? t("notch.claude.staleAt", { time: updated })
				: usage?.state === "unavailable"
					? t("notch.claude.unavailable")
					: updated
						? t("notch.claude.updatedAt", { time: updated })
						: null;

	return (
		<div className="sys-panel" role="region" aria-label={t("notch.claude.title")}>
			<div className="sys-header">
				<span className="sys-title">{t("notch.claude.title")}</span>
				{note && <span className="claude-note">{note}</span>}
				<button
					type="button"
					className="claude-refresh"
					aria-label={t("notch.claude.refresh")}
					title={t("notch.claude.refresh")}
					disabled={refreshing}
					onClick={(event) => {
						event.stopPropagation();
						void refresh();
					}}
				>
					<RefreshCw
						className={refreshing ? "claude-refresh-icon--spin" : undefined}
						size={11}
						strokeWidth={2.2}
					/>
				</button>
			</div>

			<div className="sys-grid claude-grid">
				<UsageTile
					icon={Timer}
					label={t("notch.claude.fiveHour")}
					window={usage?.fiveHour}
					now={now}
				/>
				<UsageTile
					icon={CalendarClock}
					label={t("notch.claude.weekly")}
					window={usage?.sevenDay}
					now={now}
				/>
				<div className="sys-tile claude-now">
					<div className="sys-tile-head">
						<Activity className="sys-tile-icon" size={11} strokeWidth={2.2} />
						<span className="sys-tile-label">{t("notch.claude.now")}</span>
					</div>
					<div className="claude-now-row">
						<span className={`claude-dot ${current?.kind === "working" ? "claude-dot--busy" : ""}`} />
						<span className="claude-now-status">
							{current ? sessionStatus(current) : t("notch.claude.idle")}
						</span>
						{current?.project && <span className="claude-now-project">{current.project}</span>}
						{claude.length > 1 && (
							<span className="claude-now-more">
								{t("notch.claude.moreSessions", { count: claude.length - 1 })}
							</span>
						)}
					</div>
				</div>
			</div>
		</div>
	);
}
