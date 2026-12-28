const {Event,CustomEvent,eventState}=__rvEventCore;
const registrations=new Map();

// Router tokens address global callbacks across scopes. Only local event
// types without a platform registration use the JS listener sets.
const environmentSites=[new Map(),new Map()];
// Direct dispatch on a local environment object still uses its own rows.
const globalRoutes=[new Map(),new Map()];
