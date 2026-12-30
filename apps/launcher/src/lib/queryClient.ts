import { QueryClient } from '@tanstack/react-query';

// Every call is answered by the Rust side on this computer. By default react-query would hold all of
// them back while the system reports no network, even the list of the instances.
const networkMode = 'always';

export const createQueryClient = () =>
  new QueryClient({
    defaultOptions: {
      // What Rust could not load without a network is asked for again once there is one.
      queries: { retry: 1, refetchOnWindowFocus: false, refetchOnReconnect: true, networkMode },
      mutations: { networkMode },
    },
  });
