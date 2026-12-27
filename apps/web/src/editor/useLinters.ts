import { linters } from '@hurriyet/core/linters';
import { useMemo, useState } from 'react';

const KEY = 'hurriyet-linters';

/** The linters the user switched on, remembered in this browser. */
export function useLinters() {
  const [ids, setIds] = useState(() => (localStorage.getItem(KEY) ?? '').split(',').filter(Boolean));
  const enabled = useMemo(() => linters.filter(({ id }) => ids.includes(id)), [ids]);

  const toggle = (id: string) => {
    const next = ids.includes(id) ? ids.filter((item) => item !== id) : [...ids, id];
    localStorage.setItem(KEY, next.join(','));
    setIds(next);
  };

  return { enabled, toggle };
}
