const ws = new WebSocket("ws://127.0.0.1:8080");
ws.onmessage = (event) => {
    console.log("Received data:", event.data);
}

ws.onopen = () => {
    console.log("WebSocket connection established");
};

ws.onclose = () => {
    console.log("WebSocket connection closed");
}

console.log("Starting...");