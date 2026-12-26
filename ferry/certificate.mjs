// A fresh self-signed certificate for the private lines in the tests.
import { generateKeyPairSync, sign } from "node:crypto"

const der = (tag, ...parts) => { const b = Buffer.concat(parts); return Buffer.concat([Buffer.from(b.length < 128 ? [tag, b.length] : [tag, 0x81, b.length]), b]) }
const pair = generateKeyPairSync("ed25519"), H = x => Buffer.from(x, "hex"), alg = H("300506032b6570"), name = der(0x30, der(0x31, der(0x30, H("0603550403"), der(0x0c, Buffer.from("ferry")))))
const about = der(0x30, H("a003020102020101"), alg, name, der(0x30, der(0x17, Buffer.from("250101000000Z")), der(0x18, Buffer.from("99991231235959Z"))), name, pair.publicKey.export({ type: "spki", format: "der" })), paper = der(0x30, about, alg, der(0x03, Buffer.from([0]), sign(null, about, pair.privateKey)))
const pem = `-----BEGIN CERTIFICATE-----\n${paper.toString("base64").replace(/.{64}/g, "$&\n")}\n-----END CERTIFICATE-----\n`
export const certificate = { key: pair.privateKey.export({ type: "pkcs8", format: "pem" }), cert: pem }
