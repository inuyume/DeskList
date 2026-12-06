import { afterEach, expect, it, vi } from "vitest";
import { debounce } from "./debounce";

afterEach(() => { vi.useRealTimers(); });

it("does not run a delayed save again after an immediate save or import", () => {
  vi.useFakeTimers();
  const save = vi.fn();
  const pending = debounce(save, 300);
  pending.schedule();
  pending.cancel();
  vi.advanceTimersByTime(300);
  expect(save).not.toHaveBeenCalled();

  pending.schedule();
  pending.schedule();
  pending.flush();
  pending.flush();
  vi.advanceTimersByTime(300);
  expect(save).toHaveBeenCalledTimes(1);
});
