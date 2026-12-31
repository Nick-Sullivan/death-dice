// Sending a bug report: the server gives us a URL, and the whole report is uploaded there as one JSON file
// (it's too big for the websocket).

/** net: an open connection. report: anything that goes in JSON. */
export async function sendReport(net, report, fetchImpl = globalThis.fetch.bind(globalThis)) {
  const body = new Blob([JSON.stringify(report)], { type: 'application/json' });
  const { url } = (await net.request('reportBug', { bytes: body.size })).data;
  const answer = await fetchImpl(url, { method: 'PUT', body });
  if (!answer.ok) throw new Error(`The upload was refused (${answer.status})`);
}
