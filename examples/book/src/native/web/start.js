export default function start(native) {
  native.function("batteryLevel", async () => (await navigator.getBattery()).level);
  native.events("batteryChanges", (_, send) => {
    const stop = new AbortController();
    navigator.getBattery?.().then((battery) => {
      battery.addEventListener("levelchange", () => send(battery.level), { signal: stop.signal });
    });
    return () => stop.abort();
  });
}
