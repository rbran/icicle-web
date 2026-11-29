import init, { greet } from "./pkg/icicle_web.js";

let initialized = false;
const messageQueue = [];

async function initialize() {
    await init();
    initialized = true;

    // Process any messages that arrived before initialization completed
    while (messageQueue.length > 0) {
        const msg = messageQueue.shift();
        handleMessage(msg);
    }
}

function handleMessage(msg) {
    if (msg === "greet") {
        try {
            greet();
            self.postMessage({ type: "done" });
        } catch (err) {
            self.postMessage({ type: "error", message: err.message || String(err) });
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
    self.postMessage({ type: "error", message: "Worker init failed: " + (err.message || String(err)) });
});
