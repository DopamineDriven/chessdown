// A stand-in for an engine, for tests of what holds one. It is a program that is talked to
// in lines, as an engine is, and everything it writes was written by Stockfish once: it is
// read from the recorded conversations in the base package's `fixtures/stockfish.txt`. No engine is run.
//
//   node fake-engine.mjs replay <conversation>
//     Has a recorded conversation again. Each line it is sent has to be the next line the
//     recording says was sent, to the letter, or it says what came and ends with 3.
//   node fake-engine.mjs silent
//     Reads, and never writes.
//   node fake-engine.mjs dies
//     Greets as Stockfish does, says when it is ready, and ends with 7 when told to search.
//   node fake-engine.mjs waits
//     Greets, says when it is ready, and searches until it is told to stop. A search to a
//     depth ends by itself.
import { readFileSync } from "node:fs";
import { createInterface } from "node:readline";

const [mode = "", name = ""] = process.argv.slice(2);
const recorded = readFileSync(
  new URL("../../__test__/fixtures/stockfish.txt", import.meta.url),
  "utf8"
).split(/\r?\n/);

/** The lines of one recorded conversation, each with the mark it begins with. */
function conversation(named) {
  const from = recorded.indexOf(`conversation\t${named}`);
  if (from < 0) throw new Error(`no conversation is named ${named}`);
  const rest = recorded.slice(from + 1);
  const end = rest.findIndex((line) => line.startsWith("conversation\t"));
  return (end < 0 ? rest : rest.slice(0, end))
    .filter((line) => /^[<>!] ?/.test(line))
    .map((line) => ({ mark: line.charAt(0), text: line.slice(1).trim() }));
}

const say = (line) => process.stdout.write(`${line}\n`);

/** What Stockfish wrote when it was greeted, up to `uciok`. */
const greeting = conversation("handshake")
  .filter((line) => line.mark === "<")
  .map((line) => line.text);
greeting.length = greeting.indexOf("uciok") + 1;

/** The lines sent to this program, one at a time, for as long as there are any. */
const sent = createInterface({ input: process.stdin })[Symbol.asyncIterator]();

if (mode === "replay") {
  for (const { mark, text } of conversation(name)) {
    if (mark === "<") say(text);
    if (mark !== ">") continue;
    const { value, done } = await sent.next();
    if (done || value !== text) {
      process.stderr.write(
        `sent ${JSON.stringify(value)} where the recording has ${JSON.stringify(text)}\n`
      );
      process.exit(3);
    }
  }
  // Whatever comes after the recording ends is waited out: `quit`, or the pipe closing.
  for await (const line of { [Symbol.asyncIterator]: () => sent }) {
    if (line === "quit") break;
  }
  process.exit(0);
}

for await (const line of { [Symbol.asyncIterator]: () => sent }) {
  if (mode === "silent") continue;
  if (line === "uci") greeting.forEach(say);
  else if (line === "isready") say("readyok");
  else if (line === "quit") process.exit(0);
  else if (line.startsWith("go ")) {
    if (mode === "dies") process.exit(7);
    // As Stockfish wrote it of start 425 after two moves.
    say(
      "info depth 1 seldepth 2 multipv 1 score cp 79 nodes 22 nps 11000 hashfull 0 time 2 pv h2h4"
    );
    if (line.includes(" depth ")) say("bestmove h2h4 ponder h7h5");
  } else if (line === "stop") say("bestmove h2h4 ponder h7h5");
}
