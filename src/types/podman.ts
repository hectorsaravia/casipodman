export interface PortMapping {
  host_ip: string;
  container_port: number;
  host_port: number;
  protocol: string;
}

export interface ContainerSummary {
  Id: string;
  Names: string[] | null;
  Image: string;
  State: string;
  Status: string | null;
  Created: number;
  Ports: PortMapping[] | null;
}

export interface ImageSummary {
  Id: string;
  RepoTags: string[] | null;
  Size: number;
  Created: number;
  /** Contenedores (en cualquier estado) que usan la imagen. */
  Containers: number;
}

export interface VolumeSummary {
  Name: string;
  Driver: string;
  Mountpoint: string;
  CreatedAt: string;
}

export interface SearchResult {
  Index: string;
  Name: string;
  Description: string;
  Stars: number;
  Official: string;
}

export interface SystemInfo {
  version: string;
}

export type ContainerAction = "start" | "stop" | "restart" | "rm";

export type PreviewKind =
  | { kind: "container"; action: ContainerAction }
  | { kind: "logs"; follow: boolean }
  | { kind: "inspect" }
  | { kind: "stats" }
  | { kind: "kube" }
  | { kind: "image_inspect" }
  | { kind: "image_history" }
  | { kind: "image_rm"; force: boolean }
  | { kind: "image_prune"; all: boolean }
  | { kind: "build"; file?: string; context?: string; options: BuildOptions }
  | { kind: "start_machine" }
  | { kind: "search" };

/** Subconjunto de `podman container inspect` que usa la vista de detalle. */
export interface ContainerInspect {
  Id: string;
  Name: string;
  Created: string;
  ImageName?: string;
  Image?: string;
  /** ID del pod al que pertenece; vacío si no está en ninguno. */
  Pod?: string;
  State?: { Status?: string; Running?: boolean; StartedAt?: string; FinishedAt?: string; ExitCode?: number };
  Config?: { Cmd?: string[] | null; Entrypoint?: string[] | string | null; WorkingDir?: string };
  HostConfig?: { RestartPolicy?: { Name?: string } };
  NetworkSettings?: { Ports?: Record<string, { HostIp: string; HostPort: string }[] | null> | null };
  Mounts?: { Type?: string; Name?: string; Source?: string; Destination?: string; RW?: boolean }[] | null;
  [key: string]: unknown;
}

/** Muestra de `podman stats`: contadores acumulados (bytes) y CPU en %. */
export interface StatsSample {
  ts: number;
  cpu: number;
  mem_usage: number;
  mem_limit: number;
  net_in: number;
  net_out: number;
  block_in: number;
  block_out: number;
  pids: number;
}

export type StatsEvent =
  | ({ kind: "sample" } & StatsSample)
  | { kind: "error"; message: string }
  | { kind: "end" };

/** Un `--build-arg NOMBRE=VALOR`. */
export interface BuildArg {
  name: string;
  value: string;
}

/** Opciones de `podman build` (`BuildOptions` en Rust). */
export interface BuildOptions {
  tag?: string;
  build_args: BuildArg[];
  no_cache: boolean;
  target?: string;
  platform?: string;
}

export interface BuildRequest {
  containerfile: string;
  context?: string;
  options: BuildOptions;
}

export type BuildEvent =
  | { kind: "line"; text: string }
  | { kind: "done"; success: boolean; image_id: string | null; error: string | null };
