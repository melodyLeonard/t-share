use web_sys::{DragEvent, Event, HtmlInputElement};
use yew::html::TargetCast;
use yew::{html, Callback, Component, Context, Html, Properties};

#[derive(Properties, PartialEq)]
pub struct Props {
    pub on_upload: Callback<web_sys::FileList>,
}

pub struct FileDropzone;

pub enum Msg {
    Files(Option<web_sys::FileList>),
}

impl Component for FileDropzone {
    type Message = Msg;
    type Properties = Props;

    fn create(_: &Context<Self>) -> Self {
        Self
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Msg) -> bool {
        if let Msg::Files(Some(files)) = msg {
            ctx.props().on_upload.emit(files);
        }
        false
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let noop_drag = Callback::from(|e: DragEvent| e.prevent_default());

        html! {
            <>
                <label for="file_upload">
                    <div
                        id="drop-container"
                        ondrop={ctx.link().callback(|event: DragEvent| {
                            event.prevent_default();
                            Msg::Files(event.data_transfer().unwrap().files())
                        })}
                        ondragover={&noop_drag}
                        ondragenter={&noop_drag}
                    >
                        <div class="icon">{"📁"}</div>
                        <p> {"Drop your files here"} </p>
                        <div class="browse-btn">{"Browse Files"}</div>
                    </div>

                <input
                    id="file_upload"
                    type="file"
                    multiple={true}
                    style="display: none;"
                    onchange={ctx.link().callback(move |e: Event| {
                        let input: HtmlInputElement = e.target_unchecked_into();
                        Msg::Files(input.files())
                    })}
                />
                </label>
             </>
        }
    }
}
