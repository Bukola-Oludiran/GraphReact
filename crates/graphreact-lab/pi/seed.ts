// The lab's one extension to Pi: it states the seed, every sampling
// setting and how much the model is to think, in each request Pi sends
// to a model.
//
// None of them is Pi's to choose, or the model's server's. The lab makes
// the seed from the message its node was handling and the store's repeat
// offset, and hands it over in GRX_LAB_SEED. The settings are the
// node's, from its props, handed over in GRX_LAB_SAMPLING. Every request
// of one Pi run has the same seed and the same settings, and nothing is
// left to the server's default.
//
// The settings name a context length as well. It is not stated here: an
// endpoint of this kind has no word for it. The lab keeps to it outside
// the container, by asking the model's server what it ran the model
// with.
const SETTINGS = [
	"temperature",
	"top_p",
	"max_tokens",
	"stop",
	"frequency_penalty",
	"presence_penalty",
	"reasoning_effort",
];

export default function (pi: any) {
	const said = process.env.GRX_LAB_SEED ?? "";
	const seed = Number(said);
	if (said === "" || !Number.isInteger(seed) || seed < 1) {
		throw new Error(`GRX_LAB_SEED must be a whole number of one or more, and is "${said}"`);
	}
	const sampling = JSON.parse(process.env.GRX_LAB_SAMPLING ?? "null");
	for (const name of SETTINGS) {
		if (sampling === null || sampling[name] === undefined) {
			throw new Error(`GRX_LAB_SAMPLING must state ${name}`);
		}
	}
	pi.on("before_provider_request", (event: any) => {
		// The limit on an answer's length goes by one name, the lab's.
		const { max_completion_tokens: _dropped, ...payload } = event.payload;
		const stated: Record<string, unknown> = { seed };
		for (const name of SETTINGS) stated[name] = sampling[name];
		return { ...payload, ...stated };
	});
}
