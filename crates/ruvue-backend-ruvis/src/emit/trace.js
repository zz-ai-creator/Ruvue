// Keep a sequence number so coalesced worker publications cannot hide lost records.
{
    const log = __rv.ref("__rvTrace", "[]");
    // A model may be forwarded after focus moves or the editor is removed.
    const redact = /* @protected */false;
    const entries = [];
    let sequence = 0;
    __rvRecordEmission = (name, args, site, key) => {
        const values = args.map(arg => {
            if (__rvLiveEvents.has(arg)) return {type: arg.type};
            if (redact) return null;
            return Array.isArray(arg) ? arg.slice() : arg;
        });
        entries.push({sequence: ++sequence, name, args: values, site, key: redact ? "" : key});
        if (entries.length > 256) entries.shift();
        log.value = JSON.stringify(entries);
    };
}
