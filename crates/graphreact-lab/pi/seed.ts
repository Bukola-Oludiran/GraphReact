// The lab's one extension to Pi: it adds the seed to every request Pi
// sends to a model.
//
// The seed is not Pi's to choose and not the model's. The lab makes it
// from the message its node was handling and the store's repeat offset,
// and hands it over in GRX_LAB_SEED. Every request of one Pi run has the
// same seed.
export default function (pi: any) {
	const said = process.env.GRX_LAB_SEED ?? "";
	const seed = Number(said);
	if (said === "" || !Number.isInteger(seed) || seed < 1) {
		throw new Error(`GRX_LAB_SEED must be a whole number of one or more, and is "${said}"`);
	}
	pi.on("before_provider_request", (event: any) => ({ ...event.payload, seed }));
}
