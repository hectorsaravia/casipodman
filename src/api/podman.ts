import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  ContainerAction,
  ContainerInspect,
  ContainerSummary,
  ImageSummary,
  PreviewKind,
  SearchResult,
  SystemInfo,
  VolumeSummary,
} from "../types/podman";

export const systemInfo = () => invoke<SystemInfo>("system_info");
export const listContainers = (all: boolean) => invoke<ContainerSummary[]>("list_containers", { all });
export const containerAction = (id: string, action: ContainerAction) =>
  invoke<void>("container_action", { id, action });
export const listImages = () => invoke<ImageSummary[]>("list_images");
export const listVolumes = () => invoke<VolumeSummary[]>("list_volumes");
export const searchImages = (term: string) => invoke<SearchResult[]>("search_images", { term });
export const inspectContainer = (id: string) => invoke<ContainerInspect>("inspect_container", { id });
export const previewCommand = (kind: PreviewKind, target?: string) =>
  invoke<string>("preview_command", { kind, target });

export const startLogs = (id: string, follow: boolean) => invoke<void>("start_logs", { id, follow });
export const stopLogs = (id: string) => invoke<void>("stop_logs", { id });
export const onLogLine = (id: string, cb: (line: string) => void): Promise<UnlistenFn> =>
  listen<string>(`logs://${id}`, (e) => cb(e.payload));
export const onLogEnd = (id: string, cb: () => void): Promise<UnlistenFn> =>
  listen(`logs://${id}/end`, () => cb());

export const errorMessage = (e: unknown): string => (typeof e === "string" ? e : String(e));
