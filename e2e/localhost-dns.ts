import dns from "node:dns";

// Chromium resolves *.localhost to loopback by itself, and so does the
// resolver of most Linux systems. Windows and macOS don't, so Node (the
// webServer check and every `request` call) gets ENOTFOUND for
// demo.localhost. Answer those names here, instead of asking everybody to
// edit their hosts file. The demo listens on 127.0.0.1 only.
const LOOPBACK = { address: "127.0.0.1", family: 4 };
const isLocal = (host: unknown) =>
  typeof host === "string" && host.toLowerCase().endsWith(".localhost");

const lookup = dns.lookup as (...args: any[]) => void;
(dns as any).lookup = (host: string, options: any, callback?: any) => {
  if (!isLocal(host)) return lookup(host, options, callback);
  const done = callback ?? options;
  if (options?.all) process.nextTick(done, null, [LOOPBACK]);
  else process.nextTick(done, null, LOOPBACK.address, LOOPBACK.family);
};

const lookupAsync = dns.promises.lookup as (...args: any[]) => Promise<any>;
(dns.promises as any).lookup = async (host: string, options?: any) => {
  if (!isLocal(host)) return lookupAsync(host, options);
  return options?.all ? [LOOPBACK] : LOOPBACK;
};
