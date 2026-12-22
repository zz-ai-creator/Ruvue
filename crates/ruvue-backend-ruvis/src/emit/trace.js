// Keep a sequence number so coalesced worker publications cannot hide lost records.
{
    const log = __rv.ref("__rvTrace", "[]");
    const entries = [];
    let sequence = 0;
    __rvRecordEmission = (name, args, site, key) => {
        entries.push({sequence: ++sequence, name, args: args.map(arg => __rvLiveEvents.has(arg) ? {type: arg.type} : Array.isArray(arg) ? arg.slice() : arg), site, key});
        if (entries.length > 256) entries.shift();
        log.value = JSON.stringify(entries);
    };
}
