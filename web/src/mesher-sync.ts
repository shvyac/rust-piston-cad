/** Shared CAD → Mesher browser handoff. Must match rust-piston-mesher. */

export const SYNC_DB_NAME = "cae-suite-sync-v1";
export const SYNC_DB_VERSION = 1;
export const SYNC_STORE = "handoff";
export const SYNC_RECORD_KEY = "cad-to-mesher";
export const SYNC_CHANNEL = "cae-suite-sync-v1";
export const SYNC_FILENAME = "piston-cad-sync.stl";
export const AUTO_SYNC_STORAGE_KEY = "piston-cad-auto-sync";
export const AUTO_SYNC_DEBOUNCE_MS = 400;

export type CadToMesherRecord = {
  version: 1;
  timestamp: number;
  filename: string;
  stlBytes: ArrayBuffer;
  source: "piston-cad";
};

export type CadUpdatedMessage = {
  type: "cad-updated";
  timestamp: number;
  filename: string;
};

export type MesherRequestCadMessage = {
  type: "mesher-request-cad";
};

export type SyncMessage = CadUpdatedMessage | MesherRequestCadMessage | { type: string };

function indexedDbAvailable(): boolean {
  try {
    return typeof indexedDB !== "undefined" && indexedDB != null;
  } catch {
    return false;
  }
}

function openSyncDb(): Promise<IDBDatabase | null> {
  if (!indexedDbAvailable()) return Promise.resolve(null);
  return new Promise((resolve) => {
    let req: IDBOpenDBRequest;
    try {
      req = indexedDB.open(SYNC_DB_NAME, SYNC_DB_VERSION);
    } catch {
      resolve(null);
      return;
    }
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(SYNC_STORE)) {
        db.createObjectStore(SYNC_STORE);
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => resolve(null);
    req.onblocked = () => resolve(null);
  });
}

function putHandoff(db: IDBDatabase, record: CadToMesherRecord): Promise<boolean> {
  return new Promise((resolve) => {
    try {
      const tx = db.transaction(SYNC_STORE, "readwrite");
      tx.objectStore(SYNC_STORE).put(record, SYNC_RECORD_KEY);
      tx.oncomplete = () => resolve(true);
      tx.onerror = () => resolve(false);
      tx.onabort = () => resolve(false);
    } catch {
      resolve(false);
    }
  });
}

export function copyStlBytes(stl: Uint8Array): ArrayBuffer {
  const copy = new Uint8Array(stl.byteLength);
  copy.set(stl);
  return copy.buffer;
}

export function readAutoSyncPreference(): boolean {
  try {
    const raw = localStorage.getItem(AUTO_SYNC_STORAGE_KEY);
    if (raw == null) return true;
    return raw !== "0" && raw !== "false";
  } catch {
    return true;
  }
}

export function writeAutoSyncPreference(enabled: boolean): void {
  try {
    localStorage.setItem(AUTO_SYNC_STORAGE_KEY, enabled ? "1" : "0");
  } catch {
    // Private mode or disabled storage: keep the in-memory toggle only.
  }
}

export class MesherSync {
  private db: IDBDatabase | null = null;
  private channel: BroadcastChannel | null = null;
  private writeChain: Promise<void> = Promise.resolve();
  private closed = false;

  constructor(private readonly getStlBytes: () => Uint8Array | null) {}

  async start(): Promise<void> {
    this.db = await openSyncDb();
    try {
      if (typeof BroadcastChannel !== "undefined") {
        this.channel = new BroadcastChannel(SYNC_CHANNEL);
        this.channel.onmessage = (ev: MessageEvent<SyncMessage>) => {
          if (this.closed) return;
          if (ev.data && ev.data.type === "mesher-request-cad") {
            void this.pushLatest();
          }
        };
      }
    } catch {
      this.channel = null;
    }
  }

  close(): void {
    this.closed = true;
    try {
      this.channel?.close();
    } catch {
      // Ignore close failures in restricted environments.
    }
    this.channel = null;
    try {
      this.db?.close();
    } catch {
      // Ignore.
    }
    this.db = null;
  }

  pushLatest(): Promise<CadToMesherRecord | null> {
    const run = this.writeChain.then(() => this.writeAndBroadcast());
    this.writeChain = run.then(
      () => undefined,
      () => undefined,
    );
    return run;
  }

  private async writeAndBroadcast(): Promise<CadToMesherRecord | null> {
    if (this.closed) return null;
    const stl = this.getStlBytes();
    if (!stl || stl.byteLength === 0) return null;

    const record: CadToMesherRecord = {
      version: 1,
      timestamp: Date.now(),
      filename: SYNC_FILENAME,
      stlBytes: copyStlBytes(stl),
      source: "piston-cad",
    };

    if (!this.db) {
      this.db = await openSyncDb();
    }
    if (this.db) {
      const ok = await putHandoff(this.db, record);
      if (!ok) return null;
    } else {
      return null;
    }

    this.broadcast({
      type: "cad-updated",
      timestamp: record.timestamp,
      filename: record.filename,
    });
    return record;
  }

  private broadcast(message: CadUpdatedMessage): void {
    try {
      this.channel?.postMessage(message);
    } catch {
      // BroadcastChannel missing or closed: IndexedDB handoff still stands.
    }
  }
}
