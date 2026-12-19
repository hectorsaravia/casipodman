import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  ContainerAction,
  ContainerInspect,
  ContainerSummary,
  ImageSummary,
  PreviewKind,
  RunOptions,
  SearchResult,
  StatsEvent,
  BuildEvent,
  BuildRequest,
  SystemInfo,
  VolumeSummary,
} from "../types/podman";

export const systemInfo = () => invoke<SystemInfo>("system_info");
export const listContainers = (all: boolean) => invoke<ContainerSummary[]>("list_containers", { all });
export const containerAction = (id: string, action: ContainerAction) =>
  invoke<void>("container_action", { id, action });
export const listImages = () => invoke<ImageSummary[]>("list_images");
export const removeImage = (id: string, force: boolean) => invoke<void>("remove_image", { id, force });
/** Devuelve los IDs de las imágenes eliminadas. */
export const pruneImages = (all: boolean) => invoke<string[]>("prune_images", { all });
/** `podman run --detach`; devuelve el ID del contenedor creado. */
export const runContainer = (options: RunOptions) => invoke<string>("run_container", { options });
export const listVolumes = () => invoke<VolumeSummary[]>("list_volumes");
export const searchImages = (term: string) => invoke<SearchResult[]>("search_images", { term });
export const inspectContainer = (id: string) => invoke<ContainerInspect>("inspect_container", { id });
export const kubeGenerate = (id: string) => invoke<string>("kube_generate", { id });
export const inspectImage = (id: string) => invoke<Record<string, unknown>>("inspect_image", { id });
export const imageContainerfile = (id: string) => invoke<string>("image_containerfile", { id });
export const readTextFile = (path: string) => invoke<string>("read_text_file", { path });
export const writeTextFile = (path: string, contents: string) => invoke<void>("write_text_file", { path, contents });
export const previewCommand = (kind: PreviewKind, target?: string) =>
  invoke<string>("preview_command", { kind, target });

export const startLogs = (id: string, follow: boolean) => invoke<void>("start_logs", { id, follow });
export const stopLogs = (id: string) => invoke<void>("stop_logs", { id });
export const onLogLine = (id: string, cb: (line: string) => void): Promise<UnlistenFn> =>
  listen<string>(`logs://${id}`, (e) => cb(e.payload));
export const onLogEnd = (id: string, cb: () => void): Promise<UnlistenFn> =>
  listen(`logs://${id}/end`, () => cb());

export const errorMessage = (e: unknown): string => (typeof e === "string" ? e : String(e));

/** Arranca `podman stats` en continuo; cada evento llega a `onEvent` por un canal propio. */
export function startStats(id: string, onEvent: (e: StatsEvent) => void): Promise<void> {
  const channel = new Channel<StatsEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("start_stats", { id, onEvent: channel });
}
export const stopStats = (id: string) => invoke<void>("stop_stats", { id });

/** Lanza `podman build`; la salida y el resultado llegan a `onEvent`. */
export function startBuild(request: BuildRequest, onEvent: (e: BuildEvent) => void): Promise<void> {
  const channel = new Channel<BuildEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("start_build", { request, onEvent: channel });
}
export const cancelBuild = () => invoke<void>("cancel_build");
