export function debounce(callback: () => void, delay: number) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  function cancel() { clearTimeout(timer); timer = undefined; }
  function schedule() {
    cancel();
    timer = setTimeout(() => { timer = undefined; callback(); }, delay);
  }
  function flush() {
    if (timer === undefined) return;
    cancel();
    callback();
  }
  return { schedule, cancel, flush };
}
