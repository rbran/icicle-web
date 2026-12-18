import init, { demo_catalog, run_demo_case } from "./pkg/icicle_web.js";

let initialized = false;
const messageQueue = [];

async function initialize() {
    await init();
    initialized = true;
    self.postMessage({ type: "ready" });

    // Process any messages that arrived before initialization completed.
    while (messageQueue.length > 0) {
        handleMessage(messageQueue.shift());
    }
}

function handleMessage(msg) {
    if (!msg || typeof msg !== "object") return;
    const { type, requestId } = msg;

    if (type === "catalog") {
        try {
            const catalog = JSON.parse(demo_catalog());
            self.postMessage({ type: "catalog", requestId, catalog });
        } catch (err) {
            self.postMessage({ type: "error", requestId, message: err.message || String(err) });
        }
    } else if (type === "run") {
        try {
            self.postMessage({ type: "progress", requestId, phase: "started" });
            const result = JSON.parse(
                run_demo_case(msg.casePath, !!msg.enableJit, !!msg.captureWat)
            );
            self.postMessage({ type: "result", requestId, result });
        } catch (err) {
            self.postMessage({ type: "error", requestId, message: err.message || String(err) });
        }
    }
}

self.onmessage = (e) => {
    if (!initialized) {
        messageQueue.push(e.data);
    } else {
        handleMessage(e.data);
    }
};

initialize().catch((err) => {
    self.postMessage({
        type: "error",
        message: "Worker init failed: " + (err.message || String(err)),
    });
});
