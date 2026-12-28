function reference(token) {
    if (!token) return null;
    const cached = references.get(token);
    if (cached) {
        const previous = weak ? cached.deref() : cached;
        if (previous) return previous;
    }
    if (references.size >= sweepAt) {
        if (weak) {
            for (const [key,ref] of references) if (!ref.deref()) references.delete(key);
        } else {
            const stale = web("0",{disconnected:Array.from(references.keys())});
            for (const key of stale || []) references.delete(key);
        }
        sweepAt = Math.max(128,references.size*2);
    }
    const element = new WebElement(nodes,token);
    references.set(token,weak ? new WeakRef(element) : element);
    return element;
}
const document={
        defaultView,
        ...environmentEvents(["visibilitychange"],()=>({visibilitychange:document.hidden})),
        hasFocus:()=>environment()?.focused ?? null,
        get hidden(){return environment()?.hidden??null},
        get visibilityState(){const h=this.hidden;return h==null?null:h?"hidden":"visible"},
        querySelector: first => reference(web("0",{first})?.[0]),
        querySelectorAll: all => nodeList(web("0",{all})),
        getElementById: byId => reference(web("0",{byId})?.[0]),
        get fullscreenElement(){return live ? reference(call("fullscreenElement")) : null},
        get activeElement(){return reference(web("0","active")?.[0])}
};
__rvEventCore.brand(document,"EventTarget");

targetMethods.set(document,methodsOf(document));
