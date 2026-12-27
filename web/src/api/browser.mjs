const algorithm = { name: "ECDSA", namedCurve: "P-256" };
const store = "keys";
const encode = (buffer) => btoa(String.fromCharCode(...new Uint8Array(buffer)));

// Keep the non-exportable private key in this browser profile and origin only.
async function keyStore(operation) {
  const db = await new Promise((resolve, reject) => {
    const request = indexedDB.open("workstation.browser", 1);
    request.onupgradeneeded = () => request.result.createObjectStore(store);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction(store, "readwrite");
      const request = operation(tx.objectStore(store));
      tx.oncomplete = () => resolve(request.result);
      tx.onabort = () => reject(tx.error);
    });
  } finally {
    db.close();
  }
}

export function forgetBrowser(app) {
  return keyStore((keys) => keys.delete(app));
}

async function post(path, body) {
  const response = await fetch("/browser/" + path, {
    method: "POST",
    mode: "same-origin",
    referrerPolicy: "same-origin",
    redirect: "error",
    cache: "no-store",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  }).catch((error) => {
    throw Object.assign(error, { unavailable: true });
  });
  if (!response.ok)
    throw Object.assign(Error("browser login failed"), {
      unavailable: response.status >= 500,
    });
  return response.text();
}

export async function browserSession(app, code) {
  let keys = await keyStore((store) => store.get(app));
  if (!keys) {
    if (!code) return null;
    keys = await crypto.subtle.generateKey(algorithm, false, [
      "sign",
      "verify",
    ]);
  }
  const key = encode(await crypto.subtle.exportKey("raw", keys.publicKey));
  const challenge = await post("challenge");
  const signature = encode(
    await crypto.subtle.sign(
      { name: algorithm.name, hash: "SHA-256" },
      keys.privateKey,
      new TextEncoder().encode(challenge),
    ),
  );
  const token = await post("session", { key, challenge, signature, code });
  if (code) await keyStore((store) => store.put(keys, app));
  return token;
}
