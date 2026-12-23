const {Event,CustomEvent,eventState}=__rvEventCore;
const registrations=new Map();

// Global element-path listeners share registration order across component scopes.
// Direct dispatch on a local environment object still uses its own rows.
const globalRoutes=[new Map(),new Map()];
