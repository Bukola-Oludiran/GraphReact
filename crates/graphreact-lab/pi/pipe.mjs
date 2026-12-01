// The wire between the lab and a Pi container, from the lab's end.
//
// The container has no network. The lab runs this inside it with
// `docker exec -i`, and so has a pipe to the socket that run.mjs
// listens on: what the lab writes goes to the socket, and what the
// socket says comes back.
import net from "node:net";

const SOCKET = "/tmp/grx-lab.sock";
const until = Date.now() + 30_000;

function connect() {
	const socket = net.connect(SOCKET);
	socket.once("connect", () => {
		process.stdin.pipe(socket);
		socket.pipe(process.stdout);
		socket.on("close", () => process.exit(0));
		process.stdin.on("end", () => socket.end());
	});
	socket.once("error", (error) => {
		// The socket is made a moment after the container starts.
		if (!socket.connecting && socket.readyState !== "closed") {
			console.error(`grx-lab: the wire broke: ${error.message}`);
			process.exit(1);
		}
		if (Date.now() > until) {
			console.error(`grx-lab: no wire to the lab: ${error.message}`);
			process.exit(1);
		}
		setTimeout(connect, 50);
	});
}

connect();
