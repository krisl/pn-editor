pub struct UpdateEvent;
pub struct Update;

use crate::engine::{Handler, System};

impl<H: Handler> System<H> for Update
where
    H::Event: From<UpdateEvent>,
{
    fn process(&mut self, handler: &mut H) {
        handler.handle(UpdateEvent.into());
    }
}
