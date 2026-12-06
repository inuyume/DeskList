import { invoke } from "@tauri-apps/api/core";
import type { AppData } from "../types/todo";
import { createDefaultData, DATA_VERSION, normalizeAppData } from "../utils/validation";

interface LoadResult { data: AppData; recovered: boolean }
interface LegacyStores { found: boolean; primary: unknown; backup: unknown }

function legacyData(value: unknown): AppData | null {
  if (value && typeof value === "object" && "version" in value &&
      typeof value.version === "number" && value.version > DATA_VERSION) {
    throw new Error("旧数据来自更高版本的 DeskList，请升级应用后重试");
  }
  return normalizeAppData(value);
}

export async function loadData(): Promise<LoadResult> {
  const existing = await invoke<LoadResult | null>("db_load");
  if (existing) return existing;

  // Only consult the old Store files if neither SQLite database exists.
  const legacy = await invoke<LegacyStores>("read_legacy_stores");
  const primary = legacyData(legacy.primary);
  const backup = legacyData(legacy.backup);
  if (legacy.found && !primary && !backup) {
    throw new Error("旧数据及备份均无法迁移。请检查应用数据目录中的 JSON 文件后重试");
  }
  // Both windows may reach initialization; the backend returns the committed winner.
  const result = await invoke<LoadResult>("db_initialize", {
    data: primary ?? backup ?? createDefaultData(), backup,
  });
  return { data: result.data, recovered: result.recovered || (!primary && !!backup) };
}

function checked(data: AppData): AppData {
  const normalized = normalizeAppData(data);
  if (!normalized) throw new Error("拒绝保存无效数据");
  return normalized;
}

export async function saveData(data: AppData, backup?: AppData): Promise<void> {
  await invoke("db_save", { data: checked(data), backup: backup ? checked(backup) : null });
}
