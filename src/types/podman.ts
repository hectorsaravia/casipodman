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
  | { kind: "start_machine" }
  | { kind: "search" };
