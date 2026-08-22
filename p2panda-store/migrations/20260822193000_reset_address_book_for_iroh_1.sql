-- SPDX-License-Identifier: MIT OR Apache-2.0

-- p2panda 0.7.1 upgrades iroh from 1.0.0 to 1.0.3. Persisted transport
-- information from 0.7.0 can no longer be decoded and is only a discovery
-- cache, so discard it. Configured bootstrap nodes are inserted again when
-- the network starts, and discovered peers repopulate the cache.
DELETE FROM topics2node_infos_v1;
DELETE FROM node_infos_v1;
