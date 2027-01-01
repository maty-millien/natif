export default ({ function: add }) => {
  const waiting = [];
  let worker;
  const start = () => {
    const worker = new Worker(new URL("worker.js", import.meta.url), { type: "module" });
    worker.onmessage = ({ data: { answer, problem } }) => {
      const { resolve, reject } = waiting.shift();
      problem === undefined ? resolve(answer) : reject(problem);
    };
    worker.onerror = ({ message }) => {
      stop();
      waiting.splice(0).forEach(({ reject }) => reject(message || "SQLite could not be loaded"));
    };
    return worker;
  };
  const stop = () => {
    worker.terminate();
    worker = undefined;
  };
  add("natif-database", (action) => new Promise((resolve, reject) => {
    worker ??= start();
    waiting.push({ resolve, reject });
    worker.postMessage(action);
  }));
};
