const IS_MAC = /Mac|iP(?:hone|ad)/.test(navigator.platform);

export const key = (keys: string) =>
  IS_MAC
    ? keys.replace('Mod+', '⌘').replace('Shift+', '⇧').replace('Alt+', '⌥')
    : keys.replace('Mod', 'Ctrl');
