let textId,rejectText,animationScope,readTextResult;
function clipboardText(...args){
    return new Promise((resolve,reject)=>{
        const id=live && call(...args);
        if(!id)return reject(Error("Clipboard busy or unavailable"));
        textId=id;rejectText=reject;
        readTextResult=()=>{
            const result=call("textResult",id);
            if(!result)return;
            deliveries.delete(readTextResult);readTextResult=undefined;
            textId=rejectText=undefined;
            if("Err" in result)reject(Error(result.Err));
            else resolve(args[0]==="readText" ? result.Ok??"" : undefined);
        };
        deliveries.set(readTextResult,CLIPBOARD);
    })
}
const frames=new Set();
