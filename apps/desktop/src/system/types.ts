// Phase 03 system telemetry types: the shapes Rust actually sends (tauri-specta "_Serialize" variants).
// Never edit bindings.ts; alias here so UI code reads naturally.
import type {
  AdapterLive_Serialize, Alert_Serialize, Container_Serialize, CpuFrame_Serialize, DiskFrame_Serialize, DiskInfo_Serialize, DiskLive_Serialize,
  DockerFrame_Serialize, Frame_Serialize, GpuFrame_Serialize, GpuInfo, GpuLive_Serialize, HealthFrame_Serialize, Insight_Serialize,
  Inventory_Serialize, MemoryFrame_Serialize, Metric_Serialize, MetricStatus, NetworkFrame_Serialize, PortFrame_Serialize, PortRow_Serialize,
  ProcRow_Serialize, ProcessDetail_Serialize, ProcessFrame_Serialize, ServiceFrame_Serialize, SvcRow_Serialize, VolumeLive_Serialize,
  WslFrame_Serialize, Topic, Rate, Client, Unit, Source,
} from "../ipc/bindings";

export type Metric = Metric_Serialize;
export type Frame = Frame_Serialize;
export type CpuFrame = CpuFrame_Serialize;
export type MemoryFrame = MemoryFrame_Serialize;
export type GpuFrame = GpuFrame_Serialize;
export type GpuLive = GpuLive_Serialize;
export type { GpuInfo };
export type DiskFrame = DiskFrame_Serialize;
export type DiskLive = DiskLive_Serialize;
export type DiskInfo = DiskInfo_Serialize;
export type VolumeLive = VolumeLive_Serialize;
export type NetworkFrame = NetworkFrame_Serialize;
export type AdapterLive = AdapterLive_Serialize;
export type ProcessFrame = ProcessFrame_Serialize;
export type ProcRow = ProcRow_Serialize;
export type ProcessDetail = ProcessDetail_Serialize;
export type ServiceFrame = ServiceFrame_Serialize;
export type SvcRow = SvcRow_Serialize;
export type PortFrame = PortFrame_Serialize;
export type PortRow = PortRow_Serialize;
export type DockerFrame = DockerFrame_Serialize;
export type Container = Container_Serialize;
export type WslFrame = WslFrame_Serialize;
export type Inventory = Inventory_Serialize;
export type HealthFrame = HealthFrame_Serialize;
export type Alert = Alert_Serialize;
export type Insight = Insight_Serialize;
export type { MetricStatus, Topic, Rate, Client, Unit, Source };

/** Latest value of every topic, shared by all surfaces (System, Home, Command, Atlas, Island). */
export interface LiveState {
  /** "native" = real data from this computer; "demo" = browser prototype (no Tauri), never mixed */
  mode: "native" | "demo";
  /** telemetry switched off in Settings */
  disabled: boolean;
  /** a subscription failed (IPC refused / engine missing) */
  error: string | null;
  /** epoch ms of the last frame per topic */
  at: Partial<Record<Topic, number>>;
  cpu?: CpuFrame; memory?: MemoryFrame; gpu?: GpuFrame; disk?: DiskFrame; network?: NetworkFrame;
  processes?: ProcessFrame; services?: ServiceFrame; ports?: PortFrame; docker?: DockerFrame; wsl?: WslFrame;
  inventory?: Inventory; health?: HealthFrame;
}

export const TOPICS: readonly Topic[] = ["cpu", "memory", "gpu", "disk", "network", "processes", "services", "ports", "docker", "wsl", "inventory", "health"];
