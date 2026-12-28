const fs = require("node:fs");
const { allowedOrigin } = require("./rules.json");

function read(size) {
  const data = Buffer.alloc(size);
  for (let i = 0; i < size;) {
    const n = fs.readSync(0, data, i, size - i, null);
    if (!n) process.exit(1);
    i += n;
  }
  return data;
}

function request() {
  const size = read(4).readUInt32LE();
  if (!size || size > 256) process.exit(1);
  return read(size).toString();
}

function reply(value) {
  const data = Buffer.from(JSON.stringify(value));
  const length = Buffer.alloc(4);
  length.writeUInt32LE(data.length);
  fs.writeSync(1, Buffer.concat([length, data]));
}

fs.appendFileSync(__filename + ".calls", "1", { mode: 0o600 });
if (process.argv[2] !== allowedOrigin) process.exit(1);
let message = request();
if (message === '{"kind":"test-ping"}') {
  reply({ ready: true });
  message = request();
}
if (message !== '{"kind":"test-fill"}') process.exit(1);
reply({ user: "test@example.invalid", password: "synthetic-only" });
