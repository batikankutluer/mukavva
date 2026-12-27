// Signs an update and prints its Sparkle appcast.
// Usage: SPARKLE_PRIVATE_KEY=… node appcast.mjs <zip> <download URL>
import { execFileSync } from 'node:child_process';
import { createPrivateKey, createPublicKey, sign } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';

const [zip, url] = process.argv.slice(2);
const secret = process.env.SPARKLE_PRIVATE_KEY;
if (!zip || !url || !secret) throw new Error('Needs a zip, a download URL and SPARKLE_PRIVATE_KEY');

const plist = execFileSync('unzip', ['-p', zip, 'Mukavva.app/Contents/Info.plist'], { encoding: 'utf8' });
const read = (key) => {
  const value = plist.match(new RegExp(`<key>${key}</key>\\s*<string>([^<]*)</string>`))?.[1];
  if (!value) throw new Error(`${key} is missing from Info.plist`);
  return value;
};

const pkcs8Prefix = Buffer.from('302e020100300506032b657004220420', 'hex');
const key = createPrivateKey({
  key: Buffer.concat([pkcs8Prefix, Buffer.from(secret, 'base64')]),
  format: 'der',
  type: 'pkcs8',
});
const publicKey = createPublicKey(key).export({ format: 'der', type: 'spki' }).subarray(-32);
if (publicKey.toString('base64') !== read('SUPublicEDKey')) {
  throw new Error('Installed apps would reject this update: the key does not match SUPublicEDKey');
}

const archive = readFileSync(zip);
const version = read('CFBundleVersion');
// The window that offers the update shows what changed in it.
const file = new URL(`releases/${version}.md`, import.meta.url);
const notes = existsSync(file) ? readFileSync(file, 'utf8').split('### Kurulum')[0].trim() : '';
const description = notes
  ? `\n      <description sparkle:format="markdown"><![CDATA[${notes.replaceAll(']]>', ']]]]><![CDATA[>')}]]></description>`
  : '';
console.log(`<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <title>${read('CFBundleName')}</title>
    <item>
      <title>${version}</title>${description}
      <pubDate>${new Date().toUTCString()}</pubDate>
      <sparkle:version>${version}</sparkle:version>
      <sparkle:shortVersionString>${read('CFBundleShortVersionString')}</sparkle:shortVersionString>
      <sparkle:minimumSystemVersion>${read('LSMinimumSystemVersion')}</sparkle:minimumSystemVersion>
      <enclosure url="${url}" length="${archive.length}" type="application/octet-stream" sparkle:edSignature="${sign(null, archive, key).toString('base64')}"/>
    </item>
  </channel>
</rss>`);
