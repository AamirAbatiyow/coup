import { buildCorpus, writeCorpus } from "./corpus.ts";

const corpus = buildCorpus();
await writeCorpus(corpus);
console.log(`wrote ${corpus.traces.length} traces to tests/parity/golden-traces.json`);
