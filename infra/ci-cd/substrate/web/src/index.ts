export function pipelineBanner(): string {
  return "coup-ci-web-gate";
}

export function checksum(input: string): number {
  let hash = 0;
  for (let i = 0; i < input.length; i += 1) {
    hash = (Math.imul(hash, 31) + input.charCodeAt(i)) >>> 0;
  }
  return hash;
}
