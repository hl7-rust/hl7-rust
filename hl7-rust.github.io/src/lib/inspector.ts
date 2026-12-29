/** The Node snapshot serialized by serde-hl7-v2. */
export interface TreeNode {
  kind: 'Group' | 'Segment' | 'Field' | 'Component' | 'Subcomponent';
  name: string;
  path: string;
  text: string;
  null: boolean;
  children: TreeNode[];
}

export type Inspection = [dictionary: string, tree: TreeNode] | string;

/**
 * Run one copy of the v2_inspect example. The WASI imports below expose
 * only in-memory stdin/stdout. A fresh instance owns each parse, including
 * its linear memory. Never forward stderr or a trap to the console.
 */
export function inspect(module: WebAssembly.Module, text: string): Inspection {
  const limit = 16 * 1024;
  if (text.length > limit) return 'Use a message of at most 16 KiB.';
  const input = new TextEncoder().encode(text);
  if (input.length > limit) return 'Use a message of at most 16 KiB.';

  let cursor = 0;
  let output = '';
  const decoder = new TextDecoder('utf-8', { fatal: true });
  let memory: WebAssembly.Memory;

  // WASI preview 1 uses little-endian pairs of 32-bit addresses and lengths.
  function transfer(iov: number, count: number, result: number, read: boolean) {
    const view = new DataView(memory.buffer);
    let total = 0;
    for (let i = 0; i < count; i++, iov += 8) {
      const start = view.getUint32(iov, true);
      const size = view.getUint32(iov + 4, true);
      const buffer = new Uint8Array(memory.buffer, start, size);
      if (read) {
        const chunk = input.subarray(cursor, cursor + size);
        buffer.set(chunk);
        cursor += chunk.length;
        total += chunk.length;
        if (cursor === input.length) break;
      } else {
        output += decoder.decode(buffer, { stream: true });
        total += size;
      }
    }
    view.setUint32(result, total, true);
    return 0;
  }

  const instance = new WebAssembly.Instance(module, {
    wasi_snapshot_preview1: {
      environ_sizes_get(count: number, bytes: number) {
        const view = new DataView(memory.buffer);
        view.setUint32(count, 0, true);
        view.setUint32(bytes, 0, true);
        return 0;
      },
      environ_get: () => 0,
      fd_read: (fd: number, iov: number, n: number, result: number) =>
        fd === 0 ? transfer(iov, n, result, true) : 8, // WASI EBADF
      fd_write: (fd: number, iov: number, n: number, result: number) =>
        fd === 1 ? transfer(iov, n, result, false) : 8,
      proc_exit() { throw new Error('Inspector exited'); }
    }
  });
  memory = instance.exports.memory as WebAssembly.Memory;
  (instance.exports._start as () => void)();
  return JSON.parse(output + decoder.decode());
}
