package dev.notey
import uniffi.notey_ffi.FormatButton
import uniffi.notey_ffi.ShownText
import uniffi.notey_ffi.activeFormat
import uniffi.notey_ffi.showText
import uniffi.notey_ffi.editorBlocks
import uniffi.notey_ffi.typeText
import uniffi.notey_ffi.toggleTask
import kotlinx.coroutines.flow.first
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.ui.graphics.SolidColor
import androidx.core.view.WindowCompat
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.ui.Alignment
import androidx.compose.ui.text.style.TextOverflow
import android.os.Bundle
import android.os.SystemClock
import kotlinx.coroutines.launch
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.ui.platform.LocalContext
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp


import androidx.compose.foundation.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.*
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.PopupProperties
import androidx.compose.ui.semantics.*
import androidx.compose.ui.focus.*
import java.time.*
import java.time.format.DateTimeFormatter

private val day = lightColorScheme(
    primary=Color(0xffaf3a03), onPrimary=Color(0xfffbf1c7), secondary=Color(0xff427b58),
    secondaryContainer=Color(0xffebdbb2), onSecondaryContainer=Color(0xff282828),
    background=Color(0xfffbf1c7), onBackground=Color(0xff282828),
    surface=Color(0xfff9f5d7), surfaceContainerLow=Color(0xfff2e5bc), surfaceContainerHigh=Color(0xfff2e5bc), onSurface=Color(0xff282828),
    onSurfaceVariant=Color(0xff504945), outline=Color(0xff7c6f64),
    outlineVariant=Color(0xffbdae93), error=Color(0xff9d0006)
)
private val night = darkColorScheme(
    primary=Color(0xfffabd2f), onPrimary=Color(0xff1d2021), secondary=Color(0xff83a598),
    secondaryContainer=Color(0xff3c3836), onSecondaryContainer=Color(0xfffabd2f),
    background=Color(0xff1d2021), onBackground=Color(0xffebdbb2),
    surface=Color(0xff141617), surfaceContainerLow=Color(0xff282828), surfaceContainerHigh=Color(0xff282828), onSurface=Color(0xffebdbb2),
    onSurfaceVariant=Color(0xffd5c4a1), outline=Color(0xff928374),
    outlineVariant=Color(0xff504945), error=Color(0xfffb4934)
)
private val palette @Composable get() = MaterialTheme.colorScheme
private val green @Composable get() = palette.secondary
private val accent @Composable get() = palette.primary
private val ink @Composable get() = palette.onSurface
private val muted @Composable get() = palette.onSurfaceVariant
private val line @Composable get() = palette.outlineVariant
private val strip @Composable get() = palette.surfaceContainerLow
private val paper @Composable get() = palette.surface
private val red @Composable get() = palette.error
private val pixel = FontFamily(Font(R.font.pixelify, FontWeight.SemiBold))
private val mono = FontFamily(Font(R.font.jetbrains_mono))
private val frame = RoundedCornerShape(4.dp)
private val reading @Composable get() = TextStyle(color=ink,fontFamily=mono,fontSize=17.sp,lineHeight=28.sp)
private val titleStyle @Composable get() = TextStyle(color=accent,fontFamily=pixel,fontWeight=FontWeight.SemiBold,
    fontSize=26.sp,lineHeight=34.sp)
private val headingStyle @Composable get() = titleStyle.copy(fontSize=20.sp,lineHeight=28.sp)
private val label @Composable get() = titleStyle.copy(color=ink,fontSize=16.sp,lineHeight=20.sp)
private val caption @Composable get() = reading.copy(fontSize=14.sp,lineHeight=20.sp,color=muted)
private val session get() = DraftSession

@Composable
private fun Action(label:String, icon:Int, modifier:Modifier=Modifier, fill:Color=strip,
                   tint:Color=ink, enabled:Boolean=true, action:()->Unit) {
    val active = enabled && session.ready
    Surface(onClick=action, enabled=active, modifier=modifier.heightIn(min=48.dp),
        color=if(active) fill else strip, shape=frame,
        border=BorderStroke(2.dp,if(!active || fill==paper) line else if(fill==strip) palette.outline else accent),
        contentColor=if(!active) muted else if(fill==accent) palette.onPrimary else tint) {
        Row(Modifier.padding(horizontal=8.dp,vertical=4.dp),Arrangement.Center,Alignment.CenterVertically) {
            Icon(painterResource(icon),null,Modifier.size(20.dp))
            if(label.isNotEmpty()) {
                Spacer(Modifier.width(4.dp))
                Text(label, style=dev.notey.label, color=LocalContentColor.current, maxLines=1)
            }
        }
    }
}

@Composable
private fun Notey(dark:Boolean, changeTheme:(Boolean)->Unit) {
    val notes = session.notes
    val trash = notes != null && session.trash
    val id = session.id
    var confirmDeleteId by remember { mutableStateOf<String?>(null) }
    var confirmEmpty by remember { mutableStateOf(false) }
    LaunchedEffect(trash) {
        if (!trash) {
            confirmDeleteId = null
            confirmEmpty = false
        }
    }
    val compact=androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp < 500 &&
        WindowInsets.ime.getBottom(androidx.compose.ui.platform.LocalDensity.current)>0
    BackHandler(notes!=null) { if(trash) session.library(false) else session.navigate(false,id) }
    Column(Modifier.fillMaxSize().background(palette.background).systemBarsPadding().imePadding()) {
        if(!compact) Row(Modifier.fillMaxWidth().background(paper).padding(horizontal=16.dp,vertical=8.dp),
            Arrangement.SpaceBetween,Alignment.CenterVertically) {
            if(notes==null || trash) Action("All Notes",R.drawable.icon_back) { session.navigate(true) }
            else Row(Modifier.weight(1f),verticalAlignment=Alignment.CenterVertically) {
                Image(painterResource(R.drawable.logo),null,Modifier.size(28.dp))
                Spacer(Modifier.width(8.dp))
                Text("All Notes",style=titleStyle,maxLines=1,overflow=TextOverflow.Ellipsis)
            }
            if(trash) Text("Trash",style=titleStyle)
            Row(horizontalArrangement=Arrangement.spacedBy(4.dp)) {
                val other = if(dark) "Light" else "Dark"
                Action(if(trash) "" else other,R.drawable.icon_theme,
                    Modifier.semantics { contentDescription="$other mode" }) { changeTheme(!dark) }
                if(notes!=null && !trash) Action("New Note",R.drawable.icon_new_note,fill=accent) { session.navigate(false) }
            }
        }
        HorizontalDivider(thickness=2.dp,color=line)
        if(session.notice.isNotEmpty()) RecoveryNotice(session.notice)
        if(notes==null) key(id) { Writing(id,compact) }
        else {
            if(session.status!="Saved") Text(session.status,Modifier.padding(8.dp))
            LazyColumn(contentPadding=PaddingValues(16.dp), verticalArrangement=Arrangement.spacedBy(16.dp)) {
                if(trash) item {
                    Column(verticalArrangement=Arrangement.spacedBy(8.dp)) {
                        Row(Modifier.fillMaxWidth().background(strip,frame).border(2.dp,line,frame).padding(16.dp), horizontalArrangement=Arrangement.spacedBy(8.dp)) {
                            Icon(painterResource(R.drawable.icon_info),null,Modifier.size(24.dp),tint=accent)
                            Text("Notes in Trash are kept for 30 days before being permanently removed.")
                        }
                        if(notes.isNotEmpty()) Action("Empty Trash",R.drawable.icon_trash,Modifier.fillMaxWidth(),fill=paper,tint=red) {
                            confirmEmpty = true
                        }
                    }
                } else item {
                    if(Updater.found!=null) {
                        Action("Update",R.drawable.icon_update,fill=accent) { Updater.show() }
                        Spacer(Modifier.height(16.dp))
                    }
                    Text("Search your notes",style=label)
                    Spacer(Modifier.height(4.dp))
                    OutlinedTextField(session.query,session::search,Modifier.fillMaxWidth(),
                        shape=frame,colors=OutlinedTextFieldDefaults.colors(focusedContainerColor=paper,unfocusedContainerColor=paper),enabled=session.ready,singleLine=true,
                        leadingIcon={ Icon(painterResource(R.drawable.icon_search),null,Modifier.size(24.dp)) },
                        trailingIcon={ FindByDate() },
                        placeholder={ Text("Type a title, word or date...") })
                    Spacer(Modifier.height(16.dp))
                    LibraryActions()
                }
                if(notes.isEmpty()) item { Text(if(trash) "Trash is empty." else "No notes match your search.") }
                items(notes,key={it.id}) { note ->
                    Surface(shape=frame,border=BorderStroke(2.dp,line),color=paper) {
                        Column(Modifier.fillMaxWidth().padding(16.dp),Arrangement.spacedBy(if(trash) 16.dp else 8.dp)) {
                            Column(Modifier.fillMaxWidth().clickable(enabled=session.ready && !trash,onClickLabel="Open note") {
                                session.navigate(false,note.id)
                            },Arrangement.spacedBy(4.dp)) {
                                Text(note.title.ifBlank{"Untitled note"},style=titleStyle.copy(color=ink,fontSize=20.sp,lineHeight=28.sp),
                                    maxLines=1,overflow=TextOverflow.Ellipsis)
                                Text(note.excerpt.ifBlank{"Empty note"},maxLines=2,overflow=TextOverflow.Ellipsis,color=muted)
                            }
                            val change = { session.library(trash) {
                                it.setTrashed(note.id,!trash)
                                if(trash) "Restored" else { session.trashed=note.id; "Saved" }
                            } }
                            val date = displayDate(note.modified,trash)
                            val day = @Composable { Text(dayLabel(note.date),style=caption.copy(color=ink)) }
                            if(trash) {
                                day()
                                Text(date,style=caption)
                                Action("Restore Note",R.drawable.icon_restore_note,Modifier.fillMaxWidth(),accent,action=change)
                                Action("Delete forever",R.drawable.icon_trash,Modifier.fillMaxWidth(),fill=paper,tint=red) {
                                    confirmDeleteId = note.id
                                }
                            } else {
                                HorizontalDivider(thickness=2.dp,color=line)
                                Row(verticalAlignment=Alignment.CenterVertically) {
                                    Column(Modifier.weight(1f)) {
                                        day()
                                        Text("Edited $date",style=caption)
                                    }
                                    Action("Trash",R.drawable.icon_trash,fill=paper,tint=red,action=change)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    val snackbar = remember { SnackbarHostState() }
    val listing = notes!=null && !trash
    LaunchedEffect(session.trashed,listing) {
        val noteId = session.trashed
        if(noteId!=null && listing) {
            val undo = snackbar.showSnackbar("Moved to Trash","Undo",duration=SnackbarDuration.Long)==SnackbarResult.ActionPerformed
            // The list may still be refreshing after the move.
            if(undo) snapshotFlow { session.ready }.first { it }
            if(undo) session.library(false) { it.setTrashed(noteId,false); "Restored" }
        }
        session.trashed = null
    }
    Box(Modifier.fillMaxSize().systemBarsPadding().imePadding(),Alignment.BottomCenter) {
        SnackbarHost(snackbar) { Snackbar(it,shape=frame,containerColor=strip,contentColor=ink,actionColor=accent) }
    }
    UpdatePopup()
    val deleteId = confirmDeleteId
    if(trash && deleteId != null) AlertDialog(
        containerColor=paper,shape=frame,
        onDismissRequest={ confirmDeleteId = null },
        text={ Text("Delete this note forever? This can't be undone.") },
        dismissButton={ TextButton({ confirmDeleteId = null }) { Text("Cancel") } },
        confirmButton={ TextButton({
            confirmDeleteId = null
            session.library(true) {
                it.deleteForever(deleteId)
                "Deleted forever"
            }
        }) { Text("Delete forever",color=red) } }
    )
    if(trash && confirmEmpty) AlertDialog(
        containerColor=paper,shape=frame,
        onDismissRequest={ confirmEmpty = false },
        text={
            val n = notes?.size ?: 0
            Text(if(n == 1) "Empty Trash? All 1 note in Trash will be permanently deleted. This can't be undone."
                else "Empty Trash? All $n notes in Trash will be permanently deleted. This can't be undone.")
        },
        dismissButton={ TextButton({ confirmEmpty = false }) { Text("Cancel") } },
        confirmButton={ TextButton({
            confirmEmpty = false
            session.library(true) {
                val n = it.emptyTrash().toInt()
                if(n == 1) "1 note deleted forever" else "$n notes deleted forever"
            }
        }) { Text("Empty Trash",color=red) } }
    )
}

private fun displayDate(value:String,trash:Boolean):String {
    val date = runCatching { Instant.parse(value).atZone(ZoneId.systemDefault()) }.getOrNull() ?: return ""
    val today = LocalDate.now()
    val day = when(date.toLocalDate()) {
        today -> "Today"
        today.minusDays(1) -> "Yesterday"
        else -> date.format(DateTimeFormatter.ofPattern("MMM d, yyyy"))
    }
    return (if(trash) "Deleted " else "") + day + date.format(DateTimeFormatter.ofPattern(", h:mm a"))
}

private val words = Regex("""\S+""")
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DayPicker(day:String,confirm:String,close:()->Unit,pick:(String)->Unit) {
    val state=rememberDatePickerState(initialSelectedDateMillis=dayMillis(day))
    DatePickerDialog(close,shape=frame,
        dismissButton={ TextButton(close) { Text("Cancel") } },
        confirmButton={ TextButton({
            state.selectedDateMillis?.let { pick(millisDay(it)) }
            close()
        }) { Text(confirm) } }) { DatePicker(state) }
}

@Composable
private fun FindByDate() {
    var picking by remember { mutableStateOf(false) }
    IconButton({ picking=true },enabled=session.ready) {
        Icon(painterResource(R.drawable.icon_calendar),"Find notes by date",Modifier.size(24.dp))
    }
    // Search reads "25 Dec 2026" but not the weekday before it.
    if(picking) DayPicker(LocalDate.now().toString(),"Find notes",{ picking=false }) { session.search(dayLabel(it).substringAfter(", ")) }
}

@Composable
private fun DiaryDate(id:String) {
    var picking by remember(id) { mutableStateOf(false) }
    Row(Modifier.clickable(enabled=session.ready,onClickLabel="Change date",role=Role.Button) { picking=true }
        .heightIn(min=48.dp).padding(end=8.dp),Arrangement.spacedBy(8.dp),Alignment.CenterVertically) {
        Icon(painterResource(R.drawable.icon_calendar),null,Modifier.size(20.dp),tint=muted)
        Text(dayLabel(session.date),style=caption)
    }
    if(picking) DayPicker(session.date,"Set date",{ picking=false }) { session.changeDate(id,it) }
}

/** Shown text with its styles. Links only open when [open] is set. */
@Composable
private fun styled(shown:ShownText,open:Boolean):AnnotatedString {
    val link=SpanStyle(color=green,textDecoration=TextDecoration.Underline)
    val heading=headingStyle.toSpanStyle().copy(color=green)
    val code=strip
    return remember(shown,open,link,heading,code) { buildAnnotatedString {
        for(run in shown.runs) withStyle(if(run.heading) heading else SpanStyle()) {
            val look=run.styles
            val style=SpanStyle(
                fontWeight=if(look.bold) FontWeight.Bold else null,
                fontStyle=if(look.italic) FontStyle.Italic else null,
                textDecoration=if(look.strike) TextDecoration.LineThrough else null,
                background=if(look.code) code else Color.Unspecified)
            val url=look.link
            if(url==null) withStyle(style) { append(run.text) }
            else if(open) withLink(LinkAnnotation.Url(url,TextLinkStyles(link.merge(style)))) { append(run.text) }
            else withStyle(link.merge(style)) { append(run.text) }
        }
    } }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ColumnScope.Writing(id:String,compact:Boolean) {
    val body = session.body
    val split = remember(body) { editorBlocks(body) }
    val tasks = split.count { it.marker >= 0 }
    // Ends when the cursor leaves, or when anything else changes the note.
    var held by remember { mutableStateOf<Held?>(null) }
    val blocks = hold(split,held?.takeIf { it.body==body })
    var count by remember { mutableIntStateOf(0) }
    LaunchedEffect(body) {
        kotlinx.coroutines.delay(120)
        count=kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) {
            words.findAll(showText(body,false).text).count()
        }
    }
    // One identity per field, so the keyboard's field can become the next item and keep its connection.
    val fields = remember { mutableListOf<Int>() }
    while(fields.size<blocks.size) fields.add((fields.maxOrNull() ?: 0)+1)
    val saved = session.status=="Saved"
    if(!compact || !saved) Row(Modifier.fillMaxWidth().background(strip).padding(horizontal=16.dp,vertical=8.dp),
        verticalAlignment=Alignment.CenterVertically) {
        if(saved) Icon(painterResource(R.drawable.icon_saved),null,Modifier.size(20.dp),green)
        Text(if(saved) "Saved on this device" else session.status,Modifier.weight(1f).padding(start=4.dp),
            style=if(saved) label else caption,color=if(saved) green else muted)
        Text("$count word"+(if(count==1) "" else "s")+" · $tasks task"+(if(tasks==1) "" else "s"),style=caption)
    }
    if(session.warning.isNotEmpty()) Text(session.warning,color=red)
    val caret = session.caret
    val caretBlock = if(caret==null) -1 else blocks.indexOfFirst { caret.end<=it.end }
    Surface(Modifier.weight(1f).fillMaxWidth().padding(if(compact) 2.dp else 16.dp),shape=frame,
        color=paper,border=BorderStroke(2.dp,line)) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(if(compact) 4.dp else 16.dp),Arrangement.spacedBy(if(compact) 4.dp else 16.dp)) {
            BasicTextField(session.title,{session.rename(id,it)},Modifier.fillMaxWidth()
                // Otherwise the text below still holds the cursor and takes the focus back.
                .onFocusChanged { if(it.isFocused) session.move(null) }.semantics { contentDescription="Note title" },
                cursorBrush=SolidColor(accent),enabled=session.ready,singleLine=true,textStyle=titleStyle.copy(color=ink),decorationBox={ field ->
                    Box { if(session.title.isEmpty()) Text("Untitled note",style=titleStyle,color=muted); field() }
                })
            DiaryDate(id)
            HorizontalDivider(thickness=2.dp,color=line)
            blocks.forEachIndexed { index, block -> key(fields[index]) {
                val requester=remember { FocusRequester() }
                val view=remember { BringIntoViewRequester() }
                val source=body.substring(block.start,block.end)
                val inner=block.start>0 && body[block.start-1]!='\n'
                val shown=remember(source,inner) { showText(source,inner) }
                val content=shown.text
                fun visible(at:Int)=shown.visible((at-block.start).coerceIn(0,source.length))
                fun place(range:TextRange)=TextRange(block.start+shown.source(range.start),block.start+shown.source(range.end))
                var field by remember { mutableStateOf(TextFieldValue(content)) }
                val at=if(index!=caretBlock || caret==null) null else TextRange(visible(caret.start),visible(caret.end))
                // An unchanged field keeps the keyboard's unfinished word.
                val value=if(field.text==content && (at==null || field.selection==at)) field else TextFieldValue(content,at ?: field.selection.coerceIn(0,content.length))
                var editing by remember { mutableStateOf(false) }
                val look=styled(shown,false)
                // Links open from a copy laid over the field until it is edited.
                val links=if(editing || shown.runs.none { it.styles.link!=null }) null else styled(shown,true)
                val style=if(block.heading) headingStyle.copy(color=green) else if(block.done)
                    reading.copy(color=muted,textDecoration=TextDecoration.LineThrough) else reading
                Row(verticalAlignment=Alignment.CenterVertically) {
                    if(block.marker>=0) Checkbox(block.done,{
                        if(session.body==body) toggleTask(body,block.marker)?.let { session.edit(id,it) }
                    },Modifier.semantics { contentDescription=content.ifBlank{"Checklist item"} },enabled=session.ready,
                        colors=CheckboxDefaults.colors(checkedColor=palette.outline,uncheckedColor=palette.outline,checkmarkColor=paper))
                    BasicTextField(value,{ next ->
                            field=next
                            if(next.text!=content) {
                                // Only an offset inside an emoji fails, and then the field goes back to the note.
                                val edit=runCatching {
                                    typeText(body,block.start.toUInt(),block.end.toUInt(),next.text,next.selection.end.toUInt(),session.typing)
                                }.getOrNull() ?: return@BasicTextField
                                val text=edit.text
                                held=if(block.marker>=0) null else Held(text,block.start,block.end+text.length-body.length)
                                // Two blocks where there was one: Enter added an item below this one.
                                // Keyboards can report the same Enter twice before a redraw.
                                if(text!=session.body && block.marker>=0 && '\n' in next.text && text.length>body.length)
                                    fields.add(index,fields.max()+1)
                                session.edit(id,text,if(!editing) null else TextRange(edit.start.toInt(),edit.end.toInt()),edit.typing)
                            // Keyboards send a last update after the field is left.
                            } else if(editing && session.body==body) session.move(place(next.selection))
                        },
                        Modifier.weight(1f).bringIntoViewRequester(view).focusRequester(requester).onFocusChanged {
                            if(editing && !it.isFocused) held=null
                            // Blocks may split as focus arrives, so record which text was meant.
                            if(!editing && it.isFocused && at==null)
                                session.move(place(value.selection))
                            editing=it.isFocused
                        }
                            .heightIn(min=if(!compact && blocks.size==1 && block.marker<0 && !block.heading) 160.dp else 32.dp)
                            .semantics { contentDescription=if(block.heading) "Heading" else if(block.marker>=0) "Checklist item" else "Note body" },
                        cursorBrush=SolidColor(accent),enabled=session.ready,
                        textStyle=style,visualTransformation={ typed ->
                            TransformedText(if(typed.text==content) look else typed,if(typed.text==content) Drawn(shown.signs) else OffsetMapping.Identity)
                        }) { input ->
                        // The field stays underneath, so a tap on the text starts editing there.
                        Box {
                            Box(if(links==null) Modifier else Modifier.matchParentSize().alpha(0f)) { input() }
                            if(links!=null) Text(links,style=style)
                        }
                    }
                }
                // Runs in the same frame, so a fast key can't land in the old place.
                DisposableEffect(caret,body) {
                    if(at!=null && !editing) requester.requestFocus()
                    onDispose {}
                }
                // A new item keeps the focus it had, so nothing else scrolls to it.
                if(at!=null && block.marker>=0) LaunchedEffect(caret,body) { view.bringIntoView() }
            } }
        }
    }
    HorizontalDivider(thickness=2.dp,color=line)
    val undo=@Composable {
        Action("Undo",R.drawable.icon_undo,enabled=session.canUndo) {session.step(false)}
        Action("Redo",R.drawable.icon_redo,enabled=session.canRedo) {session.step(true)}
    }
    val row=Modifier.fillMaxWidth().background(paper)
    if(compact) Row(row.horizontalScroll(rememberScrollState()).padding(horizontal=16.dp,vertical=4.dp),Arrangement.spacedBy(4.dp)) {
        FormatKeys(Modifier.width(48.dp))
        undo()
    } else Column(row.padding(horizontal=8.dp,vertical=8.dp),Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement=Arrangement.spacedBy(2.dp)) { FormatKeys(Modifier.weight(1f)) }
        Row(horizontalArrangement=Arrangement.spacedBy(8.dp)) { undo() }
    }
}

@Composable
private fun FormatKey(name:String,icon:Int,on:Boolean,modifier:Modifier,press:()->Unit) {
    Surface(checked=on,onCheckedChange={ press() },modifier=modifier.height(48.dp).semantics { contentDescription=name },enabled=session.ready,shape=frame,
        color=if(on) palette.secondaryContainer else strip,contentColor=if(on) palette.onSecondaryContainer else ink,
        border=BorderStroke(2.dp,if(on) accent else line)) {
        Box(contentAlignment=Alignment.Center) { Icon(painterResource(icon),null,Modifier.size(24.dp)) }
    }
}

@Composable
private fun FormatKeys(modifier:Modifier) {
    val body=session.body
    val caret=session.caret
    val typing=session.typing
    val active=remember(body,caret,typing) { activeFormat(body,session.selection,typing) }
    var more by remember { mutableStateOf(false) }
    var closed by remember { mutableLongStateOf(0) }
    var linking by remember { mutableStateOf(false) }
    for((button,name,icon) in listOf(
        Triple(FormatButton.Heading,"Heading",R.drawable.icon_heading),
        Triple(FormatButton.Bullets,"Bullets",R.drawable.icon_bullets),
        Triple(FormatButton.Numbers,"Numbers",R.drawable.icon_numbers),
        Triple(FormatButton.Checklist,"Checklist",R.drawable.icon_checklist),
    )) FormatKey(name,icon,active.line==button,modifier) { session.press(button) }
    FormatKey("Bold",R.drawable.icon_bold,active.styles.bold,modifier) { session.press(FormatButton.Bold) }
    FormatKey("Italic",R.drawable.icon_italic,active.styles.italic,modifier) { session.press(FormatButton.Italic) }
    Box(modifier) {
        FormatKey("More",R.drawable.icon_more,more,Modifier.fillMaxWidth()) {
            // The same tap has just closed the menu as a tap outside it.
            more=!more && SystemClock.uptimeMillis()-closed>500
        }
        BackHandler(more) { more=false }
        // Taking the focus would close the keyboard.
        DropdownMenu(more,{ more=false; closed=SystemClock.uptimeMillis() },properties=PopupProperties(focusable=false),
            shape=frame,containerColor=strip,border=BorderStroke(2.dp,line)) {
            @Composable
            fun item(name:String,icon:Int,on:Boolean=false,enabled:Boolean=true,action:()->Unit) = DropdownMenuItem(
                { Text(name,style=label,color=LocalContentColor.current) },{ more=false; action() },enabled=enabled,
                modifier=Modifier.semantics { if(on) stateDescription="On" },
                leadingIcon={ Icon(painterResource(icon),null,Modifier.size(24.dp)) },
                trailingIcon=if(on) {{ Icon(painterResource(R.drawable.icon_saved),null,Modifier.size(20.dp),green) }} else null)
            item("Quote",R.drawable.icon_quote,active.line==FormatButton.Quote) { session.press(FormatButton.Quote) }
            item("Crossed out",R.drawable.icon_strike,active.styles.strike) { session.press(FormatButton.Strike) }
            item("Link",R.drawable.icon_link,active.styles.link!=null) { linking=true }
            item("Dividing line",R.drawable.icon_divider) { session.press(FormatButton.Divider) }
            item("Move in",R.drawable.icon_move_in,enabled=active.canMoveIn) { session.press(FormatButton.MoveIn) }
            item("Move out",R.drawable.icon_move_out,enabled=active.canMoveOut) { session.press(FormatButton.MoveOut) }
        }
    }
    if(linking) LinkDialog(active.styles.link) { linking=false }
}

@Composable
private fun LinkDialog(link:String?,close:()->Unit) {
    var address by remember { mutableStateOf(link.orEmpty()) }
    var wrong by remember { mutableStateOf(false) }
    AlertDialog(close,shape=frame,title={ Text("Link") },
        text={
            OutlinedTextField(address,{ address=it; wrong=false },label={ Text("Web address") },singleLine=true,isError=wrong,
                keyboardOptions=KeyboardOptions(keyboardType=KeyboardType.Uri),
                supportingText=if(wrong) {{ Text("Use an address like example.com") }} else null)
        },
        dismissButton={
            if(link!=null) TextButton({ session.press(FormatButton.Unlink); close() }) { Text("Remove link") }
            TextButton(close) { Text("Cancel") }
        },
        confirmButton={ TextButton({ if(session.press(FormatButton.Link(address))) close() else wrong=true }) { Text("Save link") } })
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val preferences = getSharedPreferences("appearance", MODE_PRIVATE)
        Updater.start(this)
        DraftSession.open(filesDir.resolve("vault").absolutePath,cacheDir.absolutePath)
        setContent {
            // Follows the phone until the user picks a theme.
            var picked by remember { mutableStateOf(if("dark" in preferences) preferences.getBoolean("dark",true) else null) }
            val dark = picked ?: isSystemInDarkTheme()
            val scheme = if(dark) night else day
            SideEffect {
                WindowCompat.getInsetsController(window,window.decorView).apply {
                    isAppearanceLightStatusBars = !dark
                    isAppearanceLightNavigationBars = !dark
                }
            }
            MaterialTheme(colorScheme=scheme, typography=Typography(bodyLarge=TextStyle(
                fontFamily=mono,fontSize=16.sp,lineHeight=25.sp),
                bodyMedium=TextStyle(fontFamily=mono,fontSize=16.sp,lineHeight=25.sp),
                headlineSmall=titleStyle.copy(color=Color.Unspecified),labelLarge=label.copy(color=Color.Unspecified))) {
                Surface(color=scheme.background,contentColor=scheme.onBackground) {
                    Notey(dark) {
                        picked=it
                        preferences.edit().putBoolean("dark",it).apply()
                    }
                }
            }
        }
    }

    override fun onResume() {
        super.onResume()
        Updater.resumed()
    }

    override fun onPause() {
        DraftSession.flush()
        Updater.paused()
        super.onPause()
    }
}

@Composable
private fun LibraryActions() {
    val session = DraftSession
    val context = LocalContext.current.applicationContext
    val resolver = context.contentResolver
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) session.library(false) { file ->
            val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                if (it.moveToFirst()) it.getString(0) else null
            } ?: error("Missing file name")
            val tmp = java.io.File.createTempFile("notey", ".import", context.cacheDir)
            try {
                resolver.openInputStream(uri)?.use { input ->
                    tmp.outputStream().use { output ->
                        copyImport(name, input, output) { context.cacheDir.usableSpace }
                    }
                } ?: error("Cannot open file")
                file.importPath(name, tmp.absolutePath)
            } finally { tmp.delete() }
        }
    }
    val markdown = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/markdown")) { uri ->
        if (uri != null) session.library(false) { file ->
            val bytes = file.body().toByteArray()
            resolver.openOutputStream(uri, "wt")?.use { it.write(bytes) } ?: error("Cannot write Markdown")
            "Exported current note"
        }
    }
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/zip")) { uri ->
        if (uri != null) session.library(false) { file ->
            val tmp = java.io.File.createTempFile("notey", ".zip", context.cacheDir)
            try {
                file.exportPath(tmp.absolutePath)
                resolver.openOutputStream(uri, "wt")?.use { output ->
                    tmp.inputStream().use { it.copyTo(output) }
                } ?: error("Cannot write archive")
            } finally { tmp.delete() }
            "Exported active notes"
        }
    }
    var dialog by remember { mutableStateOf(false) }
    Row(horizontalArrangement=Arrangement.spacedBy(8.dp)) {
        Action("Trash (${session.trashCount})",R.drawable.icon_trash,Modifier.weight(1f)) { session.library(true) }
        Action("Backup",R.drawable.icon_backup,Modifier.weight(1f)) { dialog=true }
    }
    if(dialog) AlertDialog(containerColor=paper,shape=frame,onDismissRequest={dialog=false},title={Text("Backup")},text={
        Column {
            TextButton({dialog=false; pick.launch(arrayOf("*/*"))}) { Text("Import") }
            TextButton({dialog=false; markdown.launch("Note.md")}) { Text("Export current note") }
            TextButton({dialog=false; export.launch("Notey.zip")}) { Text("Save backup") }
        }
    },confirmButton={TextButton({dialog=false}) {Text("Close")}})
}

@Composable
private fun UpdatePopup() {
    val update = Updater.found ?: return
    val typing = WindowInsets.ime.getBottom(androidx.compose.ui.platform.LocalDensity.current)>0
    LaunchedEffect(Updater.asking,typing) { if(Updater.asking && !typing) Updater.show() }
    if(!Updater.shown) return
    val progress = Updater.progress
    val busy = progress!=null || Updater.installing
    val context = LocalContext.current
    AlertDialog(containerColor=paper,shape=frame,
        onDismissRequest={ if(!busy) Updater.notNow() },
        // A stray tap outside should not count as an answer.
        properties=androidx.compose.ui.window.DialogProperties(dismissOnClickOutside=false),
        title={ Text("An update is ready") },
        text={
            Column(verticalArrangement=Arrangement.spacedBy(12.dp)) {
                if(Updater.installing) Text("Follow Android's steps to finish.")
                else if(progress!=null) {
                    Text("Downloading… ${(progress*100).toInt()}%")
                    LinearProgressIndicator({progress},Modifier.fillMaxWidth(),color=accent,trackColor=strip)
                } else {
                    if(Updater.problem.isNotEmpty()) Text(Updater.problem,color=red)
                    Text("Notey ${update.version}. Your notes stay where they are.")
                    if(!context.packageManager.canRequestPackageInstalls())
                        Text("Android will ask you to allow Notey to install apps. This is needed only once.")
                }
            }
        },
        confirmButton={ if(!busy) TextButton(Updater::update) { Text(if(Updater.problem.isEmpty()) "Update now" else "Try again") } },
        dismissButton={
            if(progress!=null && !Updater.installing) TextButton(Updater::cancel) { Text("Cancel") }
            else if(!busy) TextButton(Updater::notNow) { Text("Not now") }
        })
}

@Composable
private fun RecoveryNotice(message:String) {
    val context=LocalContext.current
    var expanded by remember { mutableStateOf(false) }
    var result by remember { mutableStateOf("") }
    val scope=rememberCoroutineScope()
    val export=rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/zip")) { uri ->
        if(uri!=null) scope.launch {
            result=try {
                kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                    val files=context.filesDir.resolve("vault/quarantine").listFiles() ?: error("Cannot read quarantine")
                    val stream=context.contentResolver.openOutputStream(uri,"wt") ?: error("Cannot open destination")
                    java.util.zip.ZipOutputStream(stream).use { zip ->
                        for(file in files.filter { it.isFile }) {
                            zip.putNextEntry(java.util.zip.ZipEntry(file.name))
                            file.inputStream().use { it.copyTo(zip) }
                            zip.closeEntry()
                        }
                    }
                }
                "Quarantine exported"
            } catch(e:Exception) { "Export failed · "+e.message }
        }
    }
    TextButton({expanded=true}) { Text("Vault notices ("+message.lines().size+") · View details") }
    if(expanded) AlertDialog(onDismissRequest={expanded=false},title={Text("Vault notices")},text={
        Column(Modifier.verticalScroll(rememberScrollState())) {
            Text(message)
            Text(result)
        }
    },confirmButton={TextButton({expanded=false}){Text("Close")}},
    dismissButton={TextButton({export.launch("Quarantine.zip")}){Text("Export quarantine")}})
}
