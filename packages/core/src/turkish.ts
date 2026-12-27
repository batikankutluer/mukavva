/** Locale rules written out by hand: the macOS app runs this code without `Intl`. */

const ALPHABET = 'abcçdefgğhıijklmnoöpqrsştuüvwxyz';
const KEPT = new Set('çğöşü');

export function toTurkishLower(text: string): string {
  return text.replace(/İ/g, 'i').replace(/I/g, 'ı').toLowerCase();
}

function sortKey(text: string): number[] {
  const letters = [...toTurkishLower(text.normalize('NFC'))].flatMap((letter) =>
    KEPT.has(letter) ? [letter] : [...letter.normalize('NFD').replace(/\p{M}/gu, '')]
  );
  return letters
    .filter((letter) => /[\p{L}\p{N}\s]/u.test(letter))
    .map((letter) => {
      const index = ALPHABET.indexOf(letter);
      if (index !== -1) return 1000 + index;
      return /\s/.test(letter) ? 0 : letter.codePointAt(0)! + (/\p{N}/u.test(letter) ? 0 : 2000);
    });
}

export function compareTurkish(a: string, b: string): number {
  const left = sortKey(a);
  const right = sortKey(b);
  for (let i = 0; i < Math.min(left.length, right.length); i++) {
    if (left[i] !== right[i]) return left[i] - right[i];
  }
  return left.length - right.length;
}
