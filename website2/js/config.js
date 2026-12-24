// Where the game server is. js/terraform.js (written by terraform, or served by the local server) defines
// `gatewayUrl` as a global; this page has no other configuration.

export function serverUrl() {
  // eslint-disable-next-line no-undef
  return typeof gatewayUrl === 'string' ? gatewayUrl : '';
}
