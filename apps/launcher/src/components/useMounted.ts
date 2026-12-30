import { useEffect, useRef } from 'react';

/** Is the component still on the page? For work that goes on after it was closed. */
export function useMounted() {
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  return mounted;
}
