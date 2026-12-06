import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { createDefaultData } from "../utils/validation";
import { loadData, saveData } from "./storageService";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const ipc = vi.mocked(invoke);
beforeEach(() => { ipc.mockReset(); });

describe("SQLite storage", () => {
  it("uses an existing SQLite result without touching old JSON files", async () => {
    const result = { data: createDefaultData(), recovered: true };
    ipc.mockResolvedValueOnce(result);
    expect(await loadData()).toEqual(result);
    expect(ipc.mock.calls).toEqual([["db_load"]]);
  });

  it("migrates the normalized legacy primary and its previous backup", async () => {
    const data = createDefaultData();
    const backup = createDefaultData();
    const old = { ...data, lists: [{ ...data.lists[0], sortOrder: 11 }] };
    ipc.mockResolvedValueOnce(null)
      .mockResolvedValueOnce({ found: true, primary: old, backup })
      .mockResolvedValueOnce({ data, recovered: false });
    expect(await loadData()).toEqual({ data, recovered: false });
    expect(ipc.mock.calls).toEqual([["db_load"], ["read_legacy_stores"], ["db_initialize", { data, backup }]]);
  });

  it("uses the legacy backup when the primary is missing or corrupt", async () => {
    const backup = createDefaultData();
    ipc.mockResolvedValueOnce(null)
      .mockResolvedValueOnce({ found: true, primary: null, backup })
      .mockResolvedValueOnce({ data: backup, recovered: false });
    expect(await loadData()).toEqual({ data: backup, recovered: true });
    expect(ipc).toHaveBeenCalledWith("db_initialize", { data: backup, backup });
  });

  it("seeds a fresh install, using the committed result if another window initialized first", async () => {
    const winner = createDefaultData();
    ipc.mockResolvedValueOnce(null)
      .mockResolvedValueOnce({ found: false, primary: null, backup: null })
      .mockResolvedValueOnce({ data: winner, recovered: false });
    expect((await loadData()).data).toEqual(winner);
    expect(ipc).toHaveBeenCalledWith("db_initialize", {
      data: expect.objectContaining({ lists: [expect.objectContaining({ name: "今天" })] }), backup: null,
    });
  });

  it.each([null, { version: 999, lists: [] }])("does not seed over unreadable legacy data", async (primary) => {
    ipc.mockResolvedValueOnce(null).mockResolvedValueOnce({ found: true, primary, backup: null });
    await expect(loadData()).rejects.toThrow();
    expect(ipc).toHaveBeenCalledTimes(2);
  });

  it("does not treat an SQLite failure as a new installation", async () => {
    ipc.mockRejectedValueOnce(new Error("unable to open database"));
    await expect(loadData()).rejects.toThrow("unable to open database");
    expect(ipc.mock.calls).toEqual([["db_load"]]);
  });

  it("saves imports and their pre-import snapshots together, reporting write failures", async () => {
    const data = createDefaultData();
    const backup = createDefaultData();
    ipc.mockRejectedValueOnce(new Error("disk full"));
    await expect(saveData(data, backup)).rejects.toThrow("disk full");
    expect(ipc).toHaveBeenCalledWith("db_save", { data, backup });
  });
});
