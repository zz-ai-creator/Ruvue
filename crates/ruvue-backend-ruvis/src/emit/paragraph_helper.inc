fn decode_paragraph((word_spacing,w,o,l):(f32,u8,u8,u8))->Result<ui::ParagraphStyle,String>{
    let word_break=match w{0=>ui::WordBreak::Normal,1=>ui::WordBreak::BreakAll,2=>ui::WordBreak::KeepAll,_=>return Err("Invalid word-break".into())};
    let overflow_wrap=match o{0=>ui::OverflowWrap::Normal,1=>ui::OverflowWrap::Anywhere,2=>ui::OverflowWrap::BreakWord,_=>return Err("Invalid overflow-wrap".into())};
    let line_break=match l{0=>ui::LineBreak::Normal,1=>ui::LineBreak::Loose,2=>ui::LineBreak::Strict,3=>ui::LineBreak::Anywhere,_=>return Err("Invalid line-break".into())};
    Ok(ui::ParagraphStyle{word_spacing,word_break,overflow_wrap,line_break})
}
